//! Название задачи показываем только вместе с соответствующим статусом INI.
use std::io::Read;
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Summary { pub(super) title: String, pub(super) stage: String, pub(super) count: u32, pub(super) started: u64 }
const MAX_BYTES: u64 = 4096;
pub(super) fn utc_now() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs() }
pub(super) fn iso_time(s: &str) -> Option<u64> {
    let b=s.as_bytes();
    if !(b.len()==24 || b.len()==20) || b[4]!=b'-' || b[7]!=b'-' || b[10]!=b'T' || b[13]!=b':' || b[16]!=b':' || *b.last()?!=b'Z' { return None; }
    let n=|a:usize,z:usize| { let b=b.get(a..z)?; if !b.iter().all(u8::is_ascii_digit) { return None; } std::str::from_utf8(b).ok()?.parse::<u64>().ok() };
    if b.len()==24 && (b[19]!=b'.' || n(20,23).is_none()) { return None; }
    let (year,month,day,h,m,s)=(n(0,4)?,n(5,7)?,n(8,10)?,n(11,13)?,n(14,16)?,n(17,19)?);
    if !(1970..=2100).contains(&year) || !(1..=12).contains(&month) || h>=24 || m>=60 || s>=60 {return None;}
    #[allow(clippy::manual_is_multiple_of)] // В Rust 1.85 целочисленный is_multiple_of ещё нестабилен.
    let leap = |y: u64| y % 400 == 0 || y % 4 == 0 && y % 100 != 0;
    let days=|y:u64,mo:u64| -> u64 { match mo { 2=>if leap(y){29}else{28},4|6|9|11=>30,_=>31 } };
    if day==0 || day>days(year,month) {return None;}
    let total=(1970..year).map(|y|if leap(y){366}else{365}).sum::<u64>()+(1..month).map(|mo|days(year,mo)).sum::<u64>()+day-1;
    Some(total*86400+h*3600+m*60+s)
}
fn parse(raw:&[u8], now:u64, status:&str, until:u64)->Option<Summary> {
    if raw.len() as u64>MAX_BYTES {return None;}
    let v:serde_json::Value=serde_json::from_slice(raw).ok()?;
    if v.get("version")?.as_u64()!=Some(1) {return None;}
    let title=v.get("title")?.as_str()?;
    // The bridge already redacts paths/prompts. Refuse unexpected characters rather than rendering arbitrary data.
    let lower=title.to_lowercase();
    let latin_drive=title.as_bytes().get(0..2).is_some_and(|b|b[0].is_ascii_alphabetic() && b[1]==b':');
    let unsafe_words=["http:","https:","file:","www.","api_key","api key","password","token","secret","bearer","пароль","токен","секрет","ключ api"];
    if title.is_empty() || title.chars().count()>56 || latin_drive || unsafe_words.iter().any(|w|lower.contains(w)) || title.chars().any(|c| !(c.is_alphanumeric() || matches!(c,' '|'-'|'_'|'·'|'('|')'|'.'|'…'|':'|','|'!'|'?'|'—'|'–'|'«'|'»'|'\''|'"'))) {return None;}
    let stage=v.get("stage")?.as_str()?;
    if !matches!(stage,"думает"|"выполняет"|"ждёт подтверждения"|"подагенты"|"готово"|"остановлен"|"инструмент") {return None;}
    let count=v.get("activeCount")?.as_u64()?;
    let (started,expires)=(iso_time(v.get("startedAt")?.as_str()?)?,iso_time(v.get("expiresAt")?.as_str()?)?);
    if count>99 || (count==0)!=matches!(stage,"готово"|"остановлен") || started>now || expires<=now || expires!=until {return None;}
    let expected=if count>1 {format!("Codex: {stage} · {count}")} else {format!("Codex: {stage}")};
    if status!=expected {return None;}
    Some(Summary {title:title.to_owned(), stage:stage.to_owned(),count:count as u32,started})
}
pub(super) fn read(status:&str, until:u64)->Option<Summary> {
    let path=std::path::PathBuf::from(std::env::var_os("APPDATA")?).join("WinRust").join("mods").join("settings").join("codex-task-summary.json");
    let mut data=Vec::new(); std::fs::File::open(path).ok()?.take(MAX_BYTES+1).read_to_end(&mut data).ok()?;
    parse(&data,utc_now(),status,until)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn summary_must_match_the_active_status() {
        let t=iso_time("2026-12-26T11:00:00Z").unwrap();
        let mut v=serde_json::json!({"version":1,"title":"Test","stage":"думает","activeCount":1,"startedAt":"2026-12-26T10:59:00Z","expiresAt":"2026-12-26T11:05:00Z"});
        let valid=|v:&serde_json::Value,status:&str,until| parse(&serde_json::to_vec(v).unwrap(),t,status,until).is_some();
        assert!(!valid(&v,"",t+300));
        assert!(!valid(&v,"Codex: думает",t+301));
        assert!(!valid(&v,"Codex: выполняет",t+300));
        assert!(!valid(&v,"Codex: думает · 2",t+300));
        assert!(valid(&v,"Codex: думает",t+300));
        v["activeCount"]=serde_json::json!(2);
        assert!(valid(&v,"Codex: думает · 2",t+300));
        v["activeCount"]=serde_json::json!(0);
        assert!(!valid(&v,"Codex: думает",t+300));
        v["stage"]=serde_json::json!("готово");
        assert!(valid(&v,"Codex: готово",t+300));
    }
    #[test] fn exact_utc_and_rejection() {
        assert_eq!(iso_time("1970-01-01T00:00:00.000Z"),Some(0)); assert_eq!(iso_time("1970-01-02T00:00:00Z"),Some(86400));
        assert_eq!(iso_time("2026-02-29T00:00:00Z"),None); assert_eq!(iso_time("2026-12-26T00:00:00+01:00"),None);
        let t=iso_time("2026-12-26T11:00:00Z").unwrap();
        let v=serde_json::json!({"version":1,"title":"Проект: Demo - аудит","stage":"думает","activeCount":1,"startedAt":"2026-12-26T10:59:00Z","expiresAt":"2026-12-26T11:05:00Z"});
        let parse=|data:&[u8],now| parse(data,now,"Codex: думает",t+300);
        let data=serde_json::to_vec(&v).unwrap(); assert_eq!(parse(&data,t).unwrap().title,"Проект: Demo - аудит");
        assert!(parse(&data,t+301).is_none()); let mut v=v;v["title"]=serde_json::json!("C:\\secret"); assert!(parse(&serde_json::to_vec(&v).unwrap(),t).is_none());
        assert!(parse(b"null",t).is_none()); assert!(parse(&vec![0;4097],t).is_none());
    }
}
