//! Turns raw recognized words into text worth pasting, without any AI and without guessing: when a rule is not sure, the
//! words stay as spoken.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Rules {
    /// "2 giờ à không 3 giờ" becomes "3 giờ".
    pub fix_self: bool,
    pub fillers: bool,
    /// "thứ nhất … thứ hai …" becomes a numbered list.
    pub lists: bool,
}

impl Default for Rules {
    fn default() -> Self {
        Self { fix_self: true, fillers: true, lists: true }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pair {
    pub from: String,
    pub to: String,
}

fn core(s: &str) -> &str {
    s.trim_matches(|c: char| !c.is_alphanumeric())
}
fn key(s: &str) -> String {
    core(s).to_lowercase()
}
fn tail(s: &str) -> &str {
    let c = s.trim_end_matches(|c: char| matches!(c, '.' | ',' | '?' | '!' | ';' | ':' | '…'));
    &s[c.len()..]
}
fn ends(s: &str) -> bool {
    tail(s).contains(['.', '?', '!', '…']) || s == "\n" || s == "\n\n"
}
fn cap(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}
fn uncap(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_lowercase().collect::<String>() + c.as_str())
}
fn at(t: &[String], i: usize, p: &[&str]) -> bool {
    // punctuation inside the phrase means it is not one phrase
    i + p.len() <= t.len() && p.iter().enumerate().all(|(k, w)| key(&t[i + k]) == *w && (k + 1 == p.len() || tail(&t[i + k]).is_empty()))
}

const FILLERS: [&[&str]; 12] = [&["ờ"], &["ờm"], &["ừm"], &["ưm"], &["ậm"], &["um"], &["umm"], &["uh"], &["uhm"], &["erm"], &["hmm"], &["kiểu", "như", "là"]];

/// Removes `t[i..j]`, keeping a sentence end it carried and the capital letter of a sentence start.
fn cut(t: &mut Vec<String>, i: usize, j: usize) {
    let start = i == 0 || ends(&t[i - 1]);
    let capital = t[i].starts_with(char::is_uppercase);
    let mark = tail(&t[j - 1]).chars().find(|c| matches!(c, '.' | '?' | '!'));
    t.drain(i..j);
    if let Some(m) = mark && i > 0 && !ends(&t[i - 1]) {
        let keep = t[i - 1].len() - tail(&t[i - 1]).len();
        t[i - 1].truncate(keep);
        t[i - 1].push(m);
    } else if start && capital && i < t.len() {
        t[i] = cap(&t[i]);
    }
}

fn fillers(t: &mut Vec<String>) {
    let mut i = 0;
    while i < t.len() {
        if let Some(p) = FILLERS.iter().find(|p| at(t, i, p)) {
            cut(t, i, i + p.len());
        } else if at(t, i, &["kiểu", "như"]) && !t.get(i + 2).is_some_and(|w| matches!(key(w).as_str(), "vậy" | "thế" | "này" | "kia" | "nào")) && (i == 0 || t[i - 1].ends_with(',') || t[i + 1].ends_with(',')) {
            cut(t, i, i + 2);
        } else {
            i += 1;
        }
    }
}

const NUMS: [&str; 22] = ["không", "một", "hai", "ba", "bốn", "năm", "sáu", "bảy", "tám", "chín", "mười", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "rưỡi"];
const DAYS: [&str; 14] = ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday", "mai", "mốt", "nay", "kia", "sáng", "chiều", "tối"];

/// What kind of thing a word is, for matching a correction with the thing it corrects.
fn alike(a: &str, b: &str) -> bool {
    let num = |s: &str| s.starts_with(|c: char| c.is_ascii_digit()) || NUMS.contains(&s);
    let day = |s: &str| DAYS.contains(&s);
    a == b || (num(a) && num(b)) || (day(a) && day(b))
}

/// Whether the phrase opens a new sentence, where a comma inside changes nothing: "Wait, no, Friday."
fn opens(t: &[String], i: usize, p: &[&str]) -> bool {
    i > 0 && ends(&t[i - 1]) && i + p.len() <= t.len() && p.iter().enumerate().all(|(k, w)| key(&t[i + k]) == *w && (k + 1 == p.len() || !ends(&t[i + k])))
}

/// 1 for a number, 2 for a day, 0 for anything else. Leaves out words that are more often something else at the end of a
/// sentence: "không" (not), "rưỡi" (and a half), "kia" (that one).
fn kind(s: &str) -> u8 {
    const MORE: [&str; 19] = ["tư", "lăm", "eleven", "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];
    const NEAR: [&str; 4] = ["today", "tomorrow", "tonight", "yesterday"];
    match s {
        "không" | "rưỡi" | "kia" => 0,
        _ if s.starts_with(|c: char| c.is_ascii_digit()) || NUMS.contains(&s) || MORE.contains(&s) => 1,
        _ if DAYS.contains(&s) || NEAR.contains(&s) => 2,
        _ => 0,
    }
}

/// Where the words start that are said again from `next` on, after a marker at `i`: "… on Monday at 2. No wait, Tuesday at 3."
/// They have to line up one by one up to the end of both sentences, with only numbers and days changed, so that nothing
/// else that was said gets lost.
fn again(t: &[String], i: usize, next: usize) -> Option<usize> {
    // these belong to the number or day after them, so that one is only a part: "two hundred five", "hôm nay"
    const GLUE: [&str; 10] = ["hôm", "mươi", "trăm", "nghìn", "ngàn", "triệu", "tỷ", "hundred", "thousand", "million"];
    const POLITE: [&str; 4] = ["nhé", "nha", "ạ", "please"];
    let from = (1..i).rev().find(|&k| ends(&t[k - 1])).unwrap_or(0).max(i.saturating_sub(6));
    (from..i).rev().find(|&k| {
        let end = next + i - k;
        if end > t.len() {
            return false;
        }
        let pairs: Vec<_> = (k..i).map(|x| (key(&t[x]), key(&t[x + next - k]))).collect();
        let first = pairs[0].0.as_str();
        let before = if k == 0 || ends(&t[k - 1]) { String::new() } else { key(&t[k - 1]) };
        let part = kind(first) > 0 && (GLUE.contains(&before.as_str()) || kind(&before) == kind(first));
        // "the blue one", and "23, no wait, 4" that may well mean 24
        let unsure = |a: &str, b: &str| (a == "one" && pairs.len() == 1 && before != "at") || (a.parse::<u32>().is_ok_and(|n| n > 20 && n % 10 > 0) && (b.len() == 1 || NUMS.contains(&b)));
        let same = pairs.iter().all(|(a, b)| a == b || (kind(a) > 0 && kind(a) == kind(b) && !unsure(a, b)));
        let last = &t[end - 1];
        // an answered question stays a question
        let over = if tail(&t[i - 1]).contains('?') { tail(last).contains('?') } else { end == t.len() || ends(last) || POLITE.contains(&key(&t[end]).as_str()) };
        !part && same && pairs.iter().any(|(a, b)| a != b) && over
    })
}

fn fix_self(t: &mut Vec<String>) {
    const MARKS: [&[&str]; 8] = [&["à", "không"], &["à", "nhầm"], &["ấy", "nhầm"], &["ý", "tôi", "là"], &["ý", "mình", "là"], &["no", "wait"], &["i", "mean"], &["wait", "no"]];
    const DROP: [&[&str]; 4] = [&["bỏ", "câu", "đó"], &["xóa", "câu", "đó"], &["bỏ", "câu", "vừa", "rồi"], &["scratch", "that"]];
    let mut i = 0;
    while i < t.len() {
        if let Some(p) = DROP.iter().find(|p| at(t, i, p)) {
            // the sentence being dropped: this one if it has words before the command, else the one before
            let mut a = i;
            if a > 0 && ends(&t[a - 1]) {
                a -= 1;
            }
            while a > 0 && !ends(&t[a - 1]) {
                a -= 1;
            }
            t.drain(a..i + p.len());
            if a < t.len() {
                t[a] = cap(&t[a]);
            }
            i = a;
            continue;
        }
        if let Some(p) = MARKS.iter().find(|p| at(t, i, p) || opens(t, i, p)) {
            let next = i + p.len();
            // the recognizer often ends the sentence at a pause, before the marker and sometimes after it too
            let pause = opens(t, i, p) && !tail(&t[next - 1]).contains('?');
            if next < t.len() && (pause || !ends(&t[next - 1])) && let Some(k) = again(t, i, next) {
                let (old, new) = (key(&t[k]), key(&t[next]));
                // "Monday" is always written so; other words take the place, and the capital, of the old one
                if !DAYS[..7].contains(&new.as_str()) {
                    let upper = (k == 0 || ends(&t[k - 1]) || old == new) && !t[k].starts_with(char::is_lowercase);
                    t[next] = if upper { cap(&t[next]) } else { uncap(&t[next]) };
                }
                // trailing off after a correction is only the pause: the sentence ends as it did before
                let last = next + i - k - 1;
                if pause && let Some(w) = t[last].strip_suffix("...").or(t[last].strip_suffix('…')) {
                    t[last] = format!("{w}{}", tail(&t[i - 1]));
                }
                t.drain(k..next);
                i = k;
                continue;
            }
            let sentence = (0..i).rev().take_while(|&k| !ends(&t[k])).last().unwrap_or(i);
            let from = sentence.max(i.saturating_sub(6));
            // a question such as "đi à không?" ends right there and is no correction
            if next < t.len() && !ends(&t[next - 1]) {
                let n = key(&t[next]);
                if let Some(k) = (from..i).rev().find(|&k| alike(&key(&t[k]), &n)) {
                    let capital = t[k].starts_with(char::is_uppercase);
                    t.drain(k..next);
                    if capital {
                        t[k] = cap(&t[k]);
                    }
                    i = k;
                    continue;
                }
            }
        }
        i += 1;
    }
}

fn breaks(t: &mut Vec<String>) {
    const LINE: [&[&str]; 2] = [&["xuống", "dòng"], &["new", "line"]];
    const PARA: [&[&str]; 3] = [&["sang", "đoạn", "mới"], &["đoạn", "mới"], &["new", "paragraph"]];
    let mut i = 0;
    while i < t.len() {
        let hit = PARA.iter().find(|p| at(t, i, p)).map(|p| (p.len(), "\n\n")).or_else(|| LINE.iter().find(|p| at(t, i, p)).map(|p| (p.len(), "\n")));
        if let Some((n, b)) = hit {
            t.splice(i..i + n, [b.to_string()]);
            if i + 1 < t.len() {
                t[i + 1] = cap(&t[i + 1]);
            }
        }
        i += 1;
    }
}

fn lists(t: &mut Vec<String>) {
    const VI: [&str; 9] = ["nhất", "hai", "ba", "tư", "năm", "sáu", "bảy", "tám", "chín"];
    const VI2: [&str; 6] = ["một", "hai", "ba", "bốn", "năm", "sáu"];
    const EN: [&str; 5] = ["first", "second", "third", "fourth", "fifth"];
    type Mark = fn(&[String], usize, usize) -> usize;
    let sets: [Mark; 3] = [
        |t, i, n| if n < VI.len() && at(t, i, &["thứ", VI[n]]) { 2 + (key(t.get(i + 2).map_or("", |s| s)) == "là") as usize } else { 0 },
        |t, i, n| if n < VI2.len() && at(t, i, &[VI2[n], "là"]) { 2 } else { 0 },
        |t, i, n| if n < EN.len() && at(t, i, &[EN[n]]) && (i == 0 || !tail(&t[i - 1]).is_empty() || !tail(&t[i]).is_empty()) { 1 } else { 0 },
    ];
    for f in sets {
        let mut hits: Vec<(usize, usize)> = vec![];
        for i in 0..t.len() {
            let n = f(t, i, hits.len());
            // each item needs something in it
            if n > 0 && i + n < t.len() && hits.last().is_none_or(|(p, m)| i > p + m) {
                hits.push((i, n));
            }
        }
        if hits.len() < 2 {
            continue;
        }
        for (k, (i, n)) in hits.iter().enumerate().rev() {
            let item = cap(&t[i + n]);
            t.splice(i..&(i + n + 1), ["\n".to_string(), format!("{}.", k + 1), item]);
        }
        for i in 0..t.len() {
            if t[i] == "\n" && i > 0 {
                let l = t[i - 1].trim_end_matches([',', ';']).to_string();
                t[i - 1] = l;
            }
        }
        if t[0] == "\n" {
            t.remove(0);
        }
        return;
    }
}

/// Replaces spoken forms with the written ones; longest first, whole words only.
fn dictionary(t: &mut Vec<String>, dict: &[Pair]) {
    let mut d: Vec<(Vec<String>, &str)> = dict.iter().map(|p| (p.from.split_whitespace().map(key).collect::<Vec<_>>(), p.to.trim())).filter(|(f, to)| !f.is_empty() && f.iter().all(|w| !w.is_empty()) && !to.is_empty()).collect();
    d.sort_by_key(|(f, _)| std::cmp::Reverse(f.len()));
    let mut i = 0;
    while i < t.len() {
        for (f, to) in &d {
            let p: Vec<&str> = f.iter().map(String::as_str).collect();
            if at(t, i, &p) {
                let end = tail(&t[i + p.len() - 1]).to_string();
                t.splice(i..i + p.len(), [format!("{to}{end}")]);
                break;
            }
        }
        i += 1;
    }
}

fn join(t: &[String]) -> String {
    let mut o = String::new();
    for w in t {
        if w.starts_with('\n') {
            o.truncate(o.trim_end_matches(' ').len());
            o.push_str(w);
        } else if !w.is_empty() {
            if !o.is_empty() && !o.ends_with('\n') {
                o.push(' ');
            }
            o.push_str(w);
        }
    }
    o.trim().to_string()
}

/// The whole local clean-up. `rules: None` keeps every word and only applies the dictionary and snippets.
pub fn clean(raw: &str, rules: Option<Rules>, dict: &[Pair], snips: &[Pair]) -> String {
    let mut t: Vec<String> = raw.split_whitespace().map(String::from).collect();
    // saying only a snippet's name gives exactly the snippet
    let said = t.iter().map(|w| key(w)).collect::<Vec<_>>().join(" ");
    let name = |p: &Pair| p.from.split_whitespace().map(key).collect::<Vec<_>>().join(" ");
    if let Some(p) = snips.iter().find(|p| !said.is_empty() && name(p) == said) {
        return p.to.clone();
    }
    if let Some(r) = rules {
        if r.fillers {
            fillers(&mut t);
        }
        if r.fix_self {
            fix_self(&mut t);
        }
        breaks(&mut t);
        if r.lists {
            lists(&mut t);
        }
    }
    dictionary(&mut t, dict);
    dictionary(&mut t, snips);
    join(&t)
}

/// Works out one dictionary entry from a manual correction: the single run of words that changed.
pub fn learn(before: &str, after: &str) -> Option<Pair> {
    let (a, b): (Vec<&str>, Vec<&str>) = (before.split_whitespace().collect(), after.split_whitespace().collect());
    let same = |x: &&str, y: &&str| key(x) == key(y);
    let p = a.iter().zip(&b).take_while(|(x, y)| same(x, y)).count();
    let s = a[p..].iter().rev().zip(b[p..].iter().rev()).take_while(|(x, y)| same(x, y)).count();
    let (x, y) = (&a[p..a.len() - s], &b[p..b.len() - s]);
    if x.is_empty() || y.is_empty() || x.len() > 5 || y.len() > 5 {
        return None;
    }
    Some(Pair { from: x.iter().map(|w| key(w)).collect::<Vec<_>>().join(" "), to: core(&y.join(" ")).to_string() })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn c(s: &str) -> String {
        clean(s, Some(Rules::default()), &[], &[])
    }
    fn p(a: &str, b: &str) -> Pair {
        Pair { from: a.into(), to: b.into() }
    }
    #[test]
    fn drops_fillers_and_keeps_sentences_whole() {
        assert_eq!(c("Ờ, mai mình họp nhé, ừm nhớ mang file."), "Mai mình họp nhé, nhớ mang file.");
        assert_eq!(c("Xong rồi ờ. Đi thôi."), "Xong rồi. Đi thôi.");
        assert_eq!(c("Um so I think, uh, we ship it."), "So I think, we ship it.");
        assert_eq!(c("ừm"), "");
        // "ừ" means yes, "à" can be a real particle, and "kiểu như vậy" is content
        assert_eq!(c("Ừ, đi à? Kiểu như vậy đó."), "Ừ, đi à? Kiểu như vậy đó.");
    }
    #[test]
    fn follows_a_self_correction_only_when_it_lines_up() {
        assert_eq!(c("Mai mình họp lúc 2 giờ à không 3 giờ nhé."), "Mai mình họp lúc 3 giờ nhé.");
        assert_eq!(c("Gửi cho anh Nam à nhầm anh Minh nhé."), "Gửi cho anh Minh nhé.");
        assert_eq!(c("Mai à không mốt mình đi."), "Mốt mình đi.");
        assert_eq!(c("Let's meet on Monday no wait Tuesday."), "Let's meet on Tuesday.");
        assert_eq!(c("Bạn có đi à không?"), "Bạn có đi à không?");
        assert_eq!(c("Trời đẹp à không biết nữa."), "Trời đẹp à không biết nữa.");
        assert_eq!(c("Gửi nó đi. Đừng gửi nữa bỏ câu đó. Để mai."), "Gửi nó đi. Để mai.");
        assert_eq!(c("Alpha beta. Gamma delta. Scratch that. New one."), "Alpha beta. New one.");
    }
    #[test]
    fn follows_a_self_correction_after_a_pause() {
        // the recognizer ends the sentence at the pause, and sometimes again after the marker
        assert_eq!(c("Let's meet tomorrow at 2. No wait, three..."), "Let's meet tomorrow at three.");
        assert_eq!(c("Let's meet tomorrow at 2. No wait. Three. Then we have dinner."), "Let's meet tomorrow at three. Then we have dinner.");
        assert_eq!(c("Let's meet on Monday. No wait, Tuesday."), "Let's meet on Tuesday.");
        assert_eq!(c("Let's meet on Monday. No wait. On Tuesday."), "Let's meet on Tuesday.");
        assert_eq!(c("Um, let's ship it on Friday. I mean Monday."), "Let's ship it on Monday.");
        assert_eq!(c("Call me on Thursday. Wait, no, Friday."), "Call me on Friday.");
        assert_eq!(c("Call me Monday. No wait. Tomorrow."), "Call me tomorrow.");
        assert_eq!(c("Call me today. No wait. Monday."), "Call me Monday.");
        assert_eq!(c("It starts at 11. No wait, twelve."), "It starts at twelve.");
        assert_eq!(c("Lunch is at one. No wait, two."), "Lunch is at two.");
        assert_eq!(c("Can we meet at two? No wait, three?"), "Can we meet at three?");
        assert_eq!(c("Monday. No wait, tomorrow."), "Tomorrow.");
        assert_eq!(c("tomorrow. No wait, Tuesday."), "Tuesday.");
        assert_eq!(c("At 2. No wait, 3. No wait, 4."), "At 4.");
        // words said again line up one by one
        assert_eq!(c("Send it on Wednesday morning. I mean, Thursday morning, please."), "Send it on Thursday morning, please.");
        assert_eq!(c("Lunch is on Monday at 2. No wait. Tuesday at 3."), "Lunch is on Tuesday at 3.");
        assert_eq!(c("Let's meet at 2 p.m. No wait, 3 p.m."), "Let's meet at 3 p.m.");
        assert_eq!(c("Mai mình họp lúc 2 giờ. À không, 3 giờ nhé."), "Mai mình họp lúc 3 giờ nhé.");
        assert_eq!(c("Mình họp thứ tư. À nhầm. Thứ năm."), "Mình họp thứ năm.");
        assert_eq!(c("Mình đi sáng mai. À, không, chiều mai."), "Mình đi chiều mai.");
        assert_eq!(c("Mai đi. À không. Mốt đi."), "Mốt đi.");
    }
    #[test]
    fn keeps_both_sentences_when_the_second_is_no_correction() {
        for s in [
            "Bạn có đi à không? Mai đi.",
            "Mai đi à không. Mốt đi.",
            "Bạn có đi không. À nhầm, hai.",
            "It's Monday. I mean what I say.",
            "We ship on Friday. I mean it.",
            "I have two cats. No wait, I have a dog too.",
            // the new sentence goes on, so its first word is not the whole correction
            "We ship on Friday. I mean, Monday is a holiday.",
            "It costs two. I mean, one of us can pay.",
            "We open Monday. I mean, Tuesday, we are closed.",
            // "at noon", "cats" and the minutes would be lost
            "Let's meet on Monday at noon. No wait, Tuesday.",
            "I have two cats. No wait, three.",
            "Họp lúc 2 giờ rưỡi. À không, 3.",
            // only a part of a number or a day: "seven eight", "twenty four", "hôm mai"
            "It leaves at 7 30. No wait, 8.",
            "She is twenty three. No wait, four.",
            "She is 23. No wait, four.",
            "It costs two hundred. No wait, thirty.",
            "Họp hôm nay. À không, mai.",
            "Mình đi sáng mai. À không, chiều.",
            // "one" is no number here, and an answered question stays a question
            "Take the blue one. No wait, two.",
            "Is it Monday? No wait, Tuesday.",
            "He said Monday. I mean Monday.",
            "Call me on Monday. Bye. No wait, Tuesday.",
            "It's Monday. No wait.",
        ] {
            assert_eq!(c(s), s);
        }
    }
    #[test]
    fn makes_lists_and_line_breaks() {
        assert_eq!(c("Cần làm thứ nhất mua cà phê, thứ hai gọi khách, thứ ba là gửi báo cáo."), "Cần làm\n1. Mua cà phê\n2. Gọi khách\n3. Gửi báo cáo.");
        assert_eq!(c("Đây là lần thứ nhất tôi đến."), "Đây là lần thứ nhất tôi đến.");
        assert_eq!(c("Thứ hai tôi đi, thứ ba tôi về."), "Thứ hai tôi đi, thứ ba tôi về.");
        assert_eq!(c("Chào anh xuống dòng em gửi file."), "Chào anh\nEm gửi file.");
        assert_eq!(c("First, buy milk. Second, call Ann."), "1. Buy milk.\n2. Call Ann.");
    }
    #[test]
    fn dictionary_and_snippets() {
        let d = [p("đíp loi", "deploy"), p("đíp", "deep"), p("ghít hắp", "GitHub")];
        assert_eq!(clean("Đíp loi lên ghít hắp, nhé.", None, &d, &[]), "deploy lên GitHub, nhé.");
        assert_eq!(clean("đíp đíp loi", None, &d, &[]), "deep deploy");
        let s = [p("chữ ký mail", "Trân trọng,\nTân")];
        assert_eq!(clean("Chữ ký mail.", None, &d, &s), "Trân trọng,\nTân");
        assert_eq!(clean("Gửi anh. Chữ ký mail", None, &d, &s), "Gửi anh. Trân trọng,\nTân");
        assert_eq!(clean("x", None, &[p("", "y"), p("x", " ")], &[]), "x");
    }
    #[test]
    fn raw_keeps_every_word() {
        assert_eq!(clean("ờ thì 2 à không 3", None, &[], &[]), "ờ thì 2 à không 3");
    }
    #[test]
    fn learns_the_changed_words() {
        assert_eq!(learn("mình đíp loi nhé.", "mình deploy nhé."), Some(p("đíp loi", "deploy")));
        assert_eq!(learn("a b c", "a b c"), None);
        assert_eq!(learn("a b", "a b c"), None);
    }
    #[test]
    fn never_panics_on_odd_input() {
        for s in ["", " ", ".", "à không", "bỏ câu đó", "thứ nhất", "thứ nhất thứ hai", "xuống dòng", ". . .", "ờ. ờ. ờ", "một là hai là", "ờ à không ờ", "first second third", "à không 3", "No wait. 3", "2. No wait.", "2. No wait. . .", "xuống dòng thứ nhất a thứ hai b"] {
            c(s);
        }
    }
}
