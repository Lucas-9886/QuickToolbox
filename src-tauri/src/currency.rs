//! 汇率查询（多源回退 + 短时内存缓存）
//!
//! 数据源均免 API Key，按顺序尝试：
//! 1. open.er-api.com（ExchangeRate-API 免费开放端点，覆盖常见法币与 TWD 等）
//! 2. api.frankfurter.app（欧洲央行参考汇率，日更）
//! 3. currency-api（jsDelivr CDN 静态汇率表）
//!
//! 结果按基准货币缓存 10 分钟；全部源失败但内存里有旧缓存时返回旧缓存并标记 `stale`，
//! 前端同时还会在 localStorage 里保留最近一次成功结果，用于重启后的离线兜底。

use crate::store::now_ms;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

const CACHE_TTL: Duration = Duration::from_secs(10 * 60);
const PROVIDER_OPEN_ER: &str = "open.er-api.com";
const PROVIDER_FRANKFURTER: &str = "Frankfurter (ECB)";
const PROVIDER_CURRENCY_API: &str = "currency-api (jsDelivr)";

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CurrencyRates {
    /// 基准货币（3 位大写代码，如 CNY）
    pub base: String,
    /// 1 单位基准货币可兑换的目标货币数量
    pub rates: BTreeMap<String, f64>,
    /// 数据源标注的更新时间（毫秒时间戳）
    pub updated_at: i64,
    /// 本机拉取成功的时间（毫秒时间戳）
    pub fetched_at: i64,
    pub provider: String,
    /// 来自后端内存缓存
    pub cached: bool,
    /// 网络请求失败后回退到旧缓存
    pub stale: bool,
}

type CacheEntry = (Instant, CurrencyRates);

fn cache() -> &'static Mutex<HashMap<String, CacheEntry>> {
    static CACHE: OnceLock<Mutex<HashMap<String, CacheEntry>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn client() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(10))
            .user_agent("QuickToolbox/0.8 (+https://github.com/Lucas-9886/QuickToolbox)")
            .build()
            .unwrap_or_else(|_| reqwest::Client::new())
    })
}

/// 规范化货币代码：去空白、转大写，只接受 3 位 ASCII 字母。
pub fn normalize_base(raw: &str) -> Result<String, String> {
    let code = raw.trim().to_ascii_uppercase();
    if code.len() != 3 || !code.bytes().all(|b| b.is_ascii_alphabetic()) {
        return Err("货币代码应为 3 位字母（例如 CNY、USD）".into());
    }
    Ok(code)
}

/// 过滤非法 / 非正数汇率，并确保基准货币自身汇率为 1。
fn finalize_rates(base: &str, raw: BTreeMap<String, f64>) -> BTreeMap<String, f64> {
    let mut out = BTreeMap::new();
    for (k, v) in raw {
        let code = k.trim().to_ascii_uppercase();
        if code.len() == 3
            && code.bytes().all(|b| b.is_ascii_alphabetic())
            && v.is_finite()
            && v > 0.0
        {
            out.insert(code, v);
        }
    }
    out.insert(base.to_string(), 1.0);
    out
}

fn make_rates(
    base: &str,
    rates: BTreeMap<String, f64>,
    updated_at: i64,
    provider: &str,
) -> Result<CurrencyRates, String> {
    let rates = finalize_rates(base, rates);
    if rates.len() <= 1 {
        return Err("汇率列表为空".into());
    }
    Ok(CurrencyRates {
        base: base.to_string(),
        rates,
        updated_at: if updated_at > 0 { updated_at } else { now_ms() },
        fetched_at: now_ms(),
        provider: provider.to_string(),
        cached: false,
        stale: false,
    })
}

#[derive(Deserialize)]
struct OpenErPayload {
    result: Option<String>,
    base_code: Option<String>,
    time_last_update_unix: Option<i64>,
    rates: Option<BTreeMap<String, f64>>,
}

fn parse_open_er(body: &str, base: &str) -> Result<(BTreeMap<String, f64>, i64), String> {
    let payload: OpenErPayload =
        serde_json::from_str(body).map_err(|e| format!("响应格式异常：{e}"))?;
    if let Some(result) = payload.result.as_deref() {
        if !result.eq_ignore_ascii_case("success") {
            return Err(format!("接口返回 {result}"));
        }
    }
    if let Some(code) = payload.base_code.as_deref() {
        if !code.eq_ignore_ascii_case(base) {
            return Err(format!("基准货币不一致：{code}"));
        }
    }
    let rates = payload.rates.ok_or("缺少 rates 字段")?;
    let updated_at = payload
        .time_last_update_unix
        .filter(|v| *v > 0)
        .map(|s| s.saturating_mul(1000))
        .unwrap_or_else(now_ms);
    Ok((rates, updated_at))
}

#[derive(Deserialize)]
struct FrankfurterPayload {
    base: Option<String>,
    rates: Option<BTreeMap<String, f64>>,
}

fn parse_frankfurter(body: &str, base: &str) -> Result<(BTreeMap<String, f64>, i64), String> {
    let payload: FrankfurterPayload =
        serde_json::from_str(body).map_err(|e| format!("响应格式异常：{e}"))?;
    if let Some(code) = payload.base.as_deref() {
        if !code.eq_ignore_ascii_case(base) {
            return Err(format!("基准货币不一致：{code}"));
        }
    }
    let rates = payload.rates.ok_or("缺少 rates 字段")?;
    Ok((rates, now_ms()))
}

fn parse_currency_api(body: &str, base: &str) -> Result<(BTreeMap<String, f64>, i64), String> {
    let root: Value = serde_json::from_str(body).map_err(|e| format!("响应格式异常：{e}"))?;
    let key = base.to_ascii_lowercase();
    let obj = root
        .get(&key)
        .and_then(|v| v.as_object())
        .ok_or("缺少对应货币的汇率表")?;
    let mut rates = BTreeMap::new();
    for (k, v) in obj {
        if k.len() == 3 && k.bytes().all(|b| b.is_ascii_alphabetic()) {
            if let Some(n) = v.as_f64() {
                if n.is_finite() && n > 0.0 {
                    rates.insert(k.to_ascii_uppercase(), n);
                }
            }
        }
    }
    Ok((rates, now_ms()))
}

async fn get_text(url: &str) -> Result<String, String> {
    let resp = client().get(url).send().await.map_err(|e| {
        if e.is_timeout() {
            "请求超时".to_string()
        } else {
            format!("网络错误：{e}")
        }
    })?;
    let status = resp.status();
    if !status.is_success() {
        return Err(format!("HTTP {}", status.as_u16()));
    }
    resp.text().await.map_err(|e| format!("读取响应失败：{e}"))
}

async fn fetch_open_er(base: &str) -> Result<CurrencyRates, String> {
    let url = format!("https://open.er-api.com/v6/latest/{base}");
    let body = get_text(&url)
        .await
        .map_err(|e| format!("{PROVIDER_OPEN_ER}：{e}"))?;
    let (rates, updated_at) =
        parse_open_er(&body, base).map_err(|e| format!("{PROVIDER_OPEN_ER}：{e}"))?;
    make_rates(base, rates, updated_at, PROVIDER_OPEN_ER)
}

async fn fetch_frankfurter(base: &str) -> Result<CurrencyRates, String> {
    let url = format!("https://api.frankfurter.app/latest?from={base}");
    let body = get_text(&url)
        .await
        .map_err(|e| format!("{PROVIDER_FRANKFURTER}：{e}"))?;
    let (rates, updated_at) =
        parse_frankfurter(&body, base).map_err(|e| format!("{PROVIDER_FRANKFURTER}：{e}"))?;
    make_rates(base, rates, updated_at, PROVIDER_FRANKFURTER)
}

async fn fetch_currency_api(base: &str) -> Result<CurrencyRates, String> {
    let lower = base.to_ascii_lowercase();
    let url = format!(
        "https://cdn.jsdelivr.net/npm/@fawazahmed0/currency-api@latest/v1/currencies/{lower}.json"
    );
    let body = get_text(&url)
        .await
        .map_err(|e| format!("{PROVIDER_CURRENCY_API}：{e}"))?;
    let (rates, updated_at) =
        parse_currency_api(&body, base).map_err(|e| format!("{PROVIDER_CURRENCY_API}：{e}"))?;
    make_rates(base, rates, updated_at, PROVIDER_CURRENCY_API)
}

/// 先后尝试三个免费汇率源；任一成功即返回。
async fn fetch_rates(base: &str) -> Result<CurrencyRates, String> {
    let mut errors: Vec<String> = Vec::new();
    match fetch_open_er(base).await {
        Ok(r) => return Ok(r),
        Err(e) => errors.push(e),
    }
    match fetch_frankfurter(base).await {
        Ok(r) => return Ok(r),
        Err(e) => errors.push(e),
    }
    match fetch_currency_api(base).await {
        Ok(r) => return Ok(r),
        Err(e) => errors.push(e),
    }
    Err(errors.join("；"))
}

/// 获取以 `base` 为基准的汇率表。`force = true` 时跳过 10 分钟内存缓存强制刷新。
#[tauri::command]
pub async fn currency_rates(base: String, force: Option<bool>) -> Result<CurrencyRates, String> {
    let base = normalize_base(&base)?;
    let force = force.unwrap_or(false);

    let cached_entry = {
        let guard = cache()
            .lock()
            .map_err(|_| "汇率缓存暂时不可用".to_string())?;
        guard.get(&base).map(|(at, rates)| (*at, rates.clone()))
    };

    if !force {
        if let Some((at, mut hit)) = cached_entry.clone() {
            if at.elapsed() < CACHE_TTL {
                hit.cached = true;
                hit.stale = false;
                return Ok(hit);
            }
        }
    }

    match fetch_rates(&base).await {
        Ok(rates) => {
            if let Ok(mut guard) = cache().lock() {
                guard.insert(base, (Instant::now(), rates.clone()));
            }
            Ok(rates)
        }
        Err(err) => {
            // 网络全部失败时退回旧缓存，让界面仍可换算并显示 "离线缓存" 提示
            if let Some((_, mut stale)) = cached_entry {
                stale.cached = true;
                stale.stale = true;
                return Ok(stale);
            }
            Err(format!("暂时无法获取汇率（{err}）"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_code_validation() {
        assert_eq!(normalize_base(" cny ").unwrap(), "CNY");
        assert_eq!(normalize_base("usd").unwrap(), "USD");
        assert!(normalize_base("").is_err());
        assert!(normalize_base("CN").is_err());
        assert!(normalize_base("C1Y").is_err());
        assert!(normalize_base("€€€").is_err());
    }

    #[test]
    fn parse_open_er_payload() {
        let body = r#"{
            "result": "success",
            "base_code": "CNY",
            "time_last_update_unix": 1798156951,
            "rates": { "USD": 0.1495, "EUR": 0.1398, "JPY": 24.21, "BAD": -1, "CNY": 1 }
        }"#;
        let (rates, updated_at) = parse_open_er(body, "CNY").unwrap();
        let out = finalize_rates("CNY", rates);
        assert_eq!(updated_at, 1798156951000);
        assert_eq!(out.get("USD"), Some(&0.1495));
        assert_eq!(out.get("CNY"), Some(&1.0));
        assert!(!out.contains_key("BAD"));
        assert_eq!(out.len(), 4);

        let failed = r#"{"result":"error","error-type":"unsupported-code"}"#;
        assert!(parse_open_er(failed, "CNY").is_err());
        let mismatch = r#"{"result":"success","base_code":"USD","rates":{"CNY":7.0}}"#;
        assert!(parse_open_er(mismatch, "CNY").is_err());
    }

    #[test]
    fn parse_frankfurter_payload() {
        let body = r#"{"amount":1.0,"base":"CNY","date":"2026-12-24","rates":{"USD":0.141,"EUR":0.13,"HKD":1.1}}"#;
        let (rates, _) = parse_frankfurter(body, "CNY").unwrap();
        let out = finalize_rates("CNY", rates);
        assert_eq!(out.get("USD"), Some(&0.141));
        assert_eq!(out.get("HKD"), Some(&1.1));
        assert_eq!(out.get("CNY"), Some(&1.0));
        assert!(parse_frankfurter(body, "USD").is_err());
    }

    #[test]
    fn parse_currency_api_payload() {
        let body = r#"{
            "date": "2026-12-24",
            "cny": { "usd": 0.149, "eur": 0.14, "aed": 0.55, "bitcoin": 0.00001, "bad": 0 }
        }"#;
        let (rates, _) = parse_currency_api(body, "CNY").unwrap();
        let out = finalize_rates("CNY", rates);
        assert_eq!(out.get("USD"), Some(&0.149));
        assert_eq!(out.get("AED"), Some(&0.55));
        assert!(out.contains_key("CNY"));
        assert!(!out.contains_key("BITCOIN"));
        assert!(!out.contains_key("BAD"));
        assert!(parse_currency_api("{}", "CNY").is_err());
    }

    #[test]
    fn empty_rates_rejected() {
        let raw = BTreeMap::new();
        assert!(make_rates("CNY", raw, 0, "test").is_err());
    }
}
