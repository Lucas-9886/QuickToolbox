//! 翻译插件后端
//!
//! 可插拔翻译引擎：
//! - `caiyun`   彩云小译（国内直连，免 Key 体验令牌；可在设置中填自己的 Token）
//! - `google`   Google 翻译公共接口（免 Key）
//! - `mymemory` MyMemory 免费接口（免 Key，兜底）
//! - `baidu`    百度翻译开放平台（国内，需在设置中填 AppID / 密钥，有免费额度）
//! - `deepl`    DeepL API（需在设置中填 Key）
//! - `llm`      OpenAI 兼容的大模型接口（需在设置中填 Base URL / Key / Model）
//!
//! `auto` 模式下按 caiyun → google → mymemory 依次尝试。翻译结果会写入本地翻译历史（最多 30 条）。

use crate::store::{new_id, now_ms, push_translate_history, Settings, TranslateHistoryItem};
use crate::AppState;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;
use std::time::Duration;
use tauri::State;

const HISTORY_MAX: usize = 30;
/// 彩云小译官方文档提供的测试 Token（免 Key 体验；不保证长期可用，可在设置里换成自己的 Token）
const CAIYUN_DEMO_TOKEN: &str = "3975l6lr5pcbvidl6jl2";

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct TranslateResult {
    pub text: String,
    pub translated: String,
    pub provider: String,
    pub from_lang: String,
    pub to_lang: String,
}

/// 轻量语种检测：CJK 字符占字母数 ≥ 20% 视为中文，否则视为英文
pub fn detect_lang(text: &str) -> &'static str {
    let cjk = text
        .chars()
        .filter(|c| ('\u{4E00}'..='\u{9FFF}').contains(c))
        .count();
    let letters = text.chars().filter(|c| c.is_alphabetic()).count().max(1);
    if cjk == 0 {
        "en"
    } else if cjk * 5 >= letters {
        "zh-CN"
    } else {
        "en"
    }
}

fn http_client() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .timeout(Duration::from_secs(12))
            .connect_timeout(Duration::from_secs(6))
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0 Safari/537.36")
            .build()
            .expect("build http client")
    })
}

fn google_code(lang: &str) -> &'static str {
    if lang.starts_with("zh") {
        "zh-CN"
    } else if lang.starts_with("en") {
        "en"
    } else {
        "en"
    }
}

async fn translate_google(text: &str, to: &str) -> Result<String, String> {
    let resp = http_client()
        .post("https://translate.googleapis.com/translate_a/single")
        .form(&[
            ("client", "gtx"),
            ("sl", "auto"),
            ("tl", google_code(to)),
            ("dt", "t"),
            ("q", text),
        ])
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status()));
    }
    let v: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
    let mut out = String::new();
    if let Some(arr) = v.get(0).and_then(|x| x.as_array()) {
        for seg in arr {
            if let Some(s) = seg.get(0).and_then(|x| x.as_str()) {
                out.push_str(s);
            }
        }
    }
    if out.trim().is_empty() {
        return Err("无结果".to_string());
    }
    Ok(out)
}

async fn translate_mymemory(text: &str, from: &str, to: &str) -> Result<String, String> {
    // MyMemory 单次请求有长度限制（≈500 字节），超长直接交给其他引擎
    if text.len() > 480 {
        return Err("文本超过 MyMemory 单次上限".to_string());
    }
    let src = google_code(from);
    let dst = google_code(to);
    let resp = http_client()
        .get("https://api.mymemory.translated.net/get")
        .query(&[("q", text), ("langpair", &format!("{src}|{dst}"))])
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status()));
    }
    let v: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
    let translated = v
        .pointer("/responseData/translatedText")
        .and_then(|x| x.as_str())
        .unwrap_or("");
    let upper = translated.to_uppercase();
    if translated.trim().is_empty()
        || upper.contains("MYMEMORY WARNING")
        || upper.contains("QUERY LENGTH LIMIT")
        || upper.contains("INVALID LANGUAGE")
    {
        return Err("额度或长度受限".to_string());
    }
    Ok(translated.to_string())
}

/// 彩云小译翻译方向：`auto2zh` / `zh2en`（仅支持中英互译方向）
fn caiyun_trans_type(from_lang: &str, to_lang: &str) -> Result<&'static str, String> {
    if to_lang.starts_with("zh") {
        Ok("auto2zh")
    } else if to_lang.starts_with("en") {
        if from_lang.starts_with("zh") {
            Ok("zh2en")
        } else {
            Err("彩云小译仅支持中英互译方向".to_string())
        }
    } else {
        Err("彩云小译暂不支持该目标语种".to_string())
    }
}

fn parse_caiyun_response(v: &serde_json::Value) -> Result<String, String> {
    let rc = v.get("rc").and_then(|x| x.as_i64()).unwrap_or(-1);
    if rc != 0 {
        let msg = v.get("msg").and_then(|x| x.as_str()).unwrap_or("");
        return Err(if msg.is_empty() { format!("rc={rc}") } else { format!("rc={rc} {msg}") });
    }
    let target = v
        .get("target")
        .and_then(|x| x.as_array())
        .ok_or_else(|| "返回缺少 target".to_string())?;
    let out = target
        .iter()
        .filter_map(|x| x.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    if out.trim().is_empty() {
        return Err("无结果".to_string());
    }
    Ok(out)
}

async fn translate_caiyun(text: &str, from_lang: &str, to_lang: &str, s: &Settings) -> Result<String, String> {
    let trans_type = caiyun_trans_type(from_lang, to_lang)?;
    let token = if s.caiyun_token.trim().is_empty() {
        CAIYUN_DEMO_TOKEN
    } else {
        s.caiyun_token.trim()
    };
    let mut body = serde_json::json!({
        "source": [text],
        "trans_type": trans_type,
        "media": "text",
        "request_id": "quicktoolbox",
    });
    if trans_type.starts_with("auto") {
        body["detect"] = serde_json::Value::Bool(true);
    }
    let resp = http_client()
        .post("https://api.interpreter.caiyunai.com/v1/translator")
        .header("X-Authorization", format!("token {token}"))
        .header("Origin", "https://fanyi.caiyunapp.com")
        .header("Referer", "https://fanyi.caiyunapp.com/")
        .json(&body)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status()));
    }
    let v: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
    parse_caiyun_response(&v)
}

fn baidu_lang(lang: &str) -> &'static str {
    if lang.starts_with("zh") {
        "zh"
    } else if lang.starts_with("en") {
        "en"
    } else {
        "auto"
    }
}

/// 百度翻译开放平台签名：md5(appid + q + salt + 密钥)，32 位小写十六进制
fn baidu_sign(app_id: &str, q: &str, salt: &str, api_key: &str) -> String {
    format!(
        "{:x}",
        md5::compute(format!("{app_id}{q}{salt}{api_key}").as_bytes())
    )
}

fn parse_baidu_response(v: &serde_json::Value) -> Result<String, String> {
    if let Some(code) = v.get("error_code") {
        let code = code
            .as_str()
            .map(|s| s.to_string())
            .unwrap_or_else(|| code.to_string());
        let msg = v.get("error_msg").and_then(|x| x.as_str()).unwrap_or("");
        return Err(format!("错误 {code} {msg}").trim().to_string());
    }
    let arr = v
        .get("trans_result")
        .and_then(|x| x.as_array())
        .ok_or_else(|| "返回缺少 trans_result".to_string())?;
    let out = arr
        .iter()
        .filter_map(|it| it.get("dst").and_then(|x| x.as_str()))
        .collect::<Vec<_>>()
        .join("\n");
    if out.trim().is_empty() {
        return Err("无结果".to_string());
    }
    Ok(out)
}

async fn translate_baidu(text: &str, to_lang: &str, s: &Settings) -> Result<String, String> {
    let app_id = s.baidu_app_id.trim();
    let key = s.baidu_api_key.trim();
    if app_id.is_empty() || key.is_empty() {
        return Err("未配置百度翻译 AppID / 密钥".to_string());
    }
    let to = baidu_lang(to_lang);
    let salt = now_ms().to_string();
    let sign = baidu_sign(app_id, text, &salt, key);
    let resp = http_client()
        .post("https://fanyi-api.baidu.com/api/trans/vip/translate")
        .form(&[
            ("q", text),
            ("from", "auto"),
            ("to", to),
            ("appid", app_id),
            ("salt", salt.as_str()),
            ("sign", sign.as_str()),
        ])
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status()));
    }
    let v: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
    parse_baidu_response(&v)
}

async fn translate_deepl(text: &str, to: &str, s: &Settings) -> Result<String, String> {
    let key = s.deepl_api_key.trim();
    if key.is_empty() {
        return Err("未配置 DeepL API Key".to_string());
    }
    let base = if s.deepl_free {
        "https://api-free.deepl.com"
    } else {
        "https://api.deepl.com"
    };
    let target = if to.starts_with("zh") { "ZH" } else { "EN" };
    let resp = http_client()
        .post(format!("{base}/v2/translate"))
        .header("Authorization", format!("DeepL-Auth-Key {key}"))
        .form(&[("text", text), ("target_lang", target)])
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status()));
    }
    let v: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
    v.pointer("/translations/0/text")
        .and_then(|x| x.as_str())
        .map(|s| s.to_string())
        .ok_or_else(|| "无结果".to_string())
}

async fn translate_llm(text: &str, from: &str, to: &str, s: &Settings) -> Result<String, String> {
    let key = s.llm_api_key.trim();
    if key.is_empty() {
        return Err("未配置大模型 API Key".to_string());
    }
    let base = s.llm_base_url.trim().trim_end_matches('/');
    if base.is_empty() {
        return Err("未配置大模型 Base URL".to_string());
    }
    let url = format!("{base}/chat/completions");
    let body = serde_json::json!({
        "model": s.llm_model.trim(),
        "temperature": 0.2,
        "messages": [
            {
                "role": "system",
                "content": format!(
                    "You are a professional translator. Translate the user's text from {from} to {to}. Output only the translation, without any explanation or quotes."
                )
            },
            { "role": "user", "content": text }
        ]
    });
    let resp = http_client()
        .post(&url)
        .bearer_auth(key)
        .json(&body)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status()));
    }
    let v: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
    v.pointer("/choices/0/message/content")
        .and_then(|x| x.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "无结果".to_string())
}

fn record_history(state: &AppState, res: &TranslateResult) {
    let mut store = state.store.lock().unwrap();
    let item = TranslateHistoryItem {
        id: new_id(),
        source: res.text.clone(),
        result: res.translated.clone(),
        from_lang: res.from_lang.clone(),
        to_lang: res.to_lang.clone(),
        provider: res.provider.clone(),
        created_at: now_ms(),
    };
    push_translate_history(&mut store.data.translate_history, item, HISTORY_MAX);
    let _ = store.save();
}

#[tauri::command]
pub async fn translate(
    state: State<'_, AppState>,
    text: String,
    from: Option<String>,
    to: Option<String>,
) -> Result<TranslateResult, String> {
    let text = text.trim().to_string();
    if text.is_empty() {
        return Err("请输入要翻译的文本".to_string());
    }
    let settings = { state.store.lock().unwrap().data.settings.clone() };

    let detected = detect_lang(&text);
    let from_req = from.unwrap_or_default();
    let from_lang = if from_req.is_empty() || from_req == "auto" {
        detected.to_string()
    } else {
        from_req
    };
    let to_lang = match to.as_deref() {
        None | Some("") | Some("auto") => {
            if from_lang.starts_with("zh") {
                "en".to_string()
            } else {
                "zh-CN".to_string()
            }
        }
        Some(other) => other.to_string(),
    };

    let providers: Vec<&str> = match settings.translate_provider.as_str() {
        "caiyun" => vec!["caiyun"],
        "google" => vec!["google"],
        "mymemory" => vec!["mymemory"],
        "baidu" => vec!["baidu"],
        "deepl" => vec!["deepl"],
        "llm" => vec!["llm"],
        // 默认自动：优先国内直连的彩云小译，再试 Google，最后 MyMemory 兜底
        _ => vec!["caiyun", "google", "mymemory"],
    };

    let mut errors: Vec<String> = Vec::new();
    for p in providers {
        let r = match p {
            "caiyun" => translate_caiyun(&text, &from_lang, &to_lang, &settings).await,
            "google" => translate_google(&text, &to_lang).await,
            "mymemory" => translate_mymemory(&text, &from_lang, &to_lang).await,
            "baidu" => translate_baidu(&text, &to_lang, &settings).await,
            "deepl" => translate_deepl(&text, &to_lang, &settings).await,
            "llm" => translate_llm(&text, &from_lang, &to_lang, &settings).await,
            _ => continue,
        };
        match r {
            Ok(translated) if !translated.trim().is_empty() => {
                let res = TranslateResult {
                    text: text.clone(),
                    translated: translated.trim().to_string(),
                    provider: p.to_string(),
                    from_lang: from_lang.clone(),
                    to_lang: to_lang.clone(),
                };
                record_history(&state, &res);
                return Ok(res);
            }
            Ok(_) => errors.push(format!("{p}: 返回为空")),
            Err(e) => errors.push(format!("{p}: {e}")),
        }
    }
    Err(format!("翻译失败（{}）。请检查网络，或在设置中配置其他翻译引擎。", errors.join("；")))
}

#[tauri::command]
pub fn translate_history_list(state: State<AppState>) -> Vec<TranslateHistoryItem> {
    state.store.lock().unwrap().data.translate_history.clone()
}

#[tauri::command]
pub fn translate_history_clear(state: State<AppState>) -> Result<(), String> {
    let mut store = state.store.lock().unwrap();
    store.data.translate_history.clear();
    store.save()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_chinese_and_english() {
        assert_eq!(detect_lang("你好，世界"), "zh-CN");
        assert_eq!(detect_lang("Hello world"), "en");
        assert_eq!(detect_lang("剪贴板 clipboard 很好用"), "zh-CN");
        assert_eq!(detect_lang("12345"), "en");
        assert_eq!(detect_lang("hello 世界 hello world"), "en");
    }

    #[test]
    fn caiyun_direction_is_valid() {
        assert_eq!(caiyun_trans_type("en", "zh-CN"), Ok("auto2zh"));
        assert_eq!(caiyun_trans_type("zh-CN", "en"), Ok("zh2en"));
        assert!(caiyun_trans_type("en", "en").is_err());
        assert!(caiyun_trans_type("zh-CN", "ja").is_err());
    }

    #[test]
    fn caiyun_response_parses_target_and_errors() {
        let ok: serde_json::Value =
            serde_json::from_str(r#"{"rc":0,"target":["你好","早上好"]}"#).unwrap();
        assert_eq!(parse_caiyun_response(&ok).unwrap(), "你好\n早上好");
        let bad: serde_json::Value = serde_json::from_str(r#"{"rc":1001,"msg":"token invalid"}"#).unwrap();
        let err = parse_caiyun_response(&bad).unwrap_err();
        assert!(err.contains("1001"));
        assert!(err.contains("token invalid"));
        let empty: serde_json::Value = serde_json::from_str(r#"{"rc":0,"target":[]}"#).unwrap();
        assert!(parse_caiyun_response(&empty).is_err());
    }

    #[test]
    fn baidu_sign_matches_md5() {
        assert_eq!(
            baidu_sign("app", "hello", "salt", "key"),
            "6f41caee5f563445e6713d84080f3f33"
        );
    }

    #[test]
    fn baidu_response_parses_result_and_errors() {
        let ok: serde_json::Value =
            serde_json::from_str(r#"{"trans_result":[{"src":"hello","dst":"你好"}]}"#).unwrap();
        assert_eq!(parse_baidu_response(&ok).unwrap(), "你好");
        let bad: serde_json::Value =
            serde_json::from_str(r#"{"error_code":"52003","error_msg":"UNAUTHORIZED USER"}"#).unwrap();
        let err = parse_baidu_response(&bad).unwrap_err();
        assert!(err.contains("52003"));
        // error_code 为数字时同样可读
        let bad_num: serde_json::Value = serde_json::from_str(r#"{"error_code":54003,"error_msg":"Invalid Access Limit"}"#).unwrap();
        assert!(parse_baidu_response(&bad_num).unwrap_err().contains("54003"));
    }
}