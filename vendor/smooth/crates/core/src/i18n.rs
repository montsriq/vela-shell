//! English is the source language; the key is the English text itself.
use crate::config::Lang;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

static LANGUAGE: AtomicU8 = AtomicU8::new(Lang::En as u8);

pub fn set_language(lang: Lang) {
    LANGUAGE.store(lang as u8, Ordering::Relaxed);
}
pub fn set_polish(on: bool) {
    set_language(if on { Lang::Pl } else { Lang::En });
}
pub fn polish() -> bool {
    LANGUAGE.load(Ordering::Relaxed) == Lang::Pl as u8
}
pub fn russian() -> bool {
    LANGUAGE.load(Ordering::Relaxed) == Lang::Ru as u8
}

fn table() -> &'static HashMap<&'static str, &'static str> {
    static T: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    T.get_or_init(|| include_str!("pl.txt").lines().filter_map(|l| l.split_once(" = ")).collect())
}

fn russian_table() -> &'static HashMap<&'static str, &'static str> {
    static T: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    T.get_or_init(|| include_str!("ru.txt").lines().filter_map(|l| l.split_once(" = ")).collect())
}

pub fn tr(en: &'static str) -> &'static str {
    if russian() {
        russian_table().get(en).copied().unwrap_or(en)
    } else if polish() {
        table().get(en).copied().unwrap_or(en)
    } else {
        en
    }
}
pub fn known(en: &str) -> bool {
    table().contains_key(en)
}

/// `n` of something, with Polish plural forms: `plural(5, "app", "apps", ["aplikacja", "aplikacje", "aplikacji"])`.
pub fn plural(n: u64, one: &str, many: &str, pl: [&str; 3]) -> String {
    let word = if russian() {
        let forms = match one {
            "file" => ["файл", "файла", "файлов"],
            "item" => ["элемент", "элемента", "элементов"],
            "character" => ["символ", "символа", "символов"],
            "display" => ["экран", "экрана", "экранов"],
            "window" => ["окно", "окна", "окон"],
            "day" => ["день", "дня", "дней"],
            "agent waits for you" => ["агент ждёт", "агента ждут", "агентов ждут"],
            "agent at work" => ["агент работает", "агента работают", "агентов работают"],
            "reset left to use" => ["сброс доступен", "сброса доступны", "сбросов доступны"],
            _ => [one, many, many],
        };
        match (n % 10, n % 100) {
            (1, t) if t != 11 => forms[0],
            (2..=4, t) if !(12..=14).contains(&t) => forms[1],
            _ => forms[2],
        }
    } else if polish() {
        match (n, n % 10, n % 100) {
            (1, ..) => pl[0],
            (_, 2..=4, t) if !(12..=14).contains(&t) => pl[1],
            _ => pl[2],
        }
    } else if n == 1 {
        one
    } else {
        many
    };
    format!("{n} {word}")
}

const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const MONTHS_PL: [&str; 12] = ["stycznia", "lutego", "marca", "kwietnia", "maja", "czerwca", "lipca", "sierpnia", "września", "października", "listopada", "grudnia"];
const MONTHS_PL_NOM: [&str; 12] = ["Styczeń", "Luty", "Marzec", "Kwiecień", "Maj", "Czerwiec", "Lipiec", "Sierpień", "Wrzesień", "Październik", "Listopad", "Grudzień"];
const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const DAYS_PL: [&str; 7] = ["poniedziałek", "wtorek", "środa", "czwartek", "piątek", "sobota", "niedziela"];
const SHORT_PL: [&str; 7] = ["pon.", "wt.", "śr.", "czw.", "pt.", "sob.", "niedz."];

const MONTHS_RU: [&str; 12] = ["января", "февраля", "марта", "апреля", "мая", "июня", "июля", "августа", "сентября", "октября", "ноября", "декабря"];
const MONTHS_RU_NOM: [&str; 12] = ["Январь", "Февраль", "Март", "Апрель", "Май", "Июнь", "Июль", "Август", "Сентябрь", "Октябрь", "Ноябрь", "Декабрь"];
const DAYS_RU: [&str; 7] = ["понедельник", "вторник", "среда", "четверг", "пятница", "суббота", "воскресенье"];
const SHORT_RU: [&str; 7] = ["пн", "вт", "ср", "чт", "пт", "сб", "вс"];

pub fn weekday(w: usize) -> &'static str {
    if russian() {
        DAYS_RU[w % 7]
    } else if polish() {
        DAYS_PL[w % 7]
    } else {
        DAYS[w % 7]
    }
}
pub fn weekday_short(w: usize) -> &'static str {
    if russian() {
        SHORT_RU[w % 7]
    } else if polish() {
        SHORT_PL[w % 7]
    } else {
        &DAYS[w % 7][..3]
    }
}
pub fn month(m: u8) -> &'static str {
    let i = (m.max(1) as usize - 1) % 12;
    if russian() {
        MONTHS_RU_NOM[i]
    } else if polish() {
        MONTHS_PL_NOM[i]
    } else {
        MONTHS[i]
    }
}
/// Polish names of days are written small, but not at the beginning of a line.
pub fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}
/// `Thursday, December 24` / `czwartek, 24 grudnia`.
pub fn long_date(d: crate::date::Date) -> String {
    let i = (d.m.max(1) as usize - 1) % 12;
    if russian() {
        format!("{}, {} {}", weekday(d.weekday()), d.d, MONTHS_RU[i])
    } else if polish() {
        format!("{}, {} {}", weekday(d.weekday()), d.d, MONTHS_PL[i])
    } else {
        format!("{}, {} {}", weekday(d.weekday()), MONTHS[i], d.d)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn plurals_and_dates() {
        let p = ["plik", "pliki", "plików"];
        let f = |n| plural(n, "file", "files", p);
        assert_eq!((f(1), f(2)), ("1 file".into(), "2 files".into()));
        set_polish(true);
        assert_eq!((0..7).map(|d| capital(weekday(d))).collect::<String>(), "PoniedziałekWtorekŚrodaCzwartekPiątekSobotaNiedziela");
        assert_eq!([f(1), f(3), f(5), f(12), f(22)], ["1 plik", "3 pliki", "5 plików", "12 plików", "22 pliki"].map(String::from));
        assert_eq!(long_date(crate::date::Date::new(2026, 12, 24)), "czwartek, 24 grudnia");
        set_polish(false);
        assert_eq!(long_date(crate::date::Date::new(2026, 12, 24)), "Thursday, December 24");
        set_language(Lang::Ru);
        assert_eq!(tr("Start"), "Пуск");
        assert_eq!([f(1), f(11), f(21), f(22), f(114)], ["1 файл", "11 файлов", "21 файл", "22 файла", "114 файлов"].map(String::from));
        assert_eq!(long_date(crate::date::Date::new(2026, 12, 24)), "четверг, 24 декабря");
        set_polish(false);
        assert_eq!(tr("Start"), "Start");
    }

    #[test]
    fn russian_dictionary_covers_the_source_and_preserves_fields() {
        let ru = russian_table();
        for key in table().keys() {
            let value = ru.get(key).unwrap_or_else(|| panic!("Пропущен перевод {key}"));
            assert!(!value.trim().is_empty());
            assert_eq!(key.matches("{}").count(), value.matches("{}").count(), "{key}");
        }
    }
}
