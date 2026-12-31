//! Speech to words by a model on OpenRouter, for people who choose one over the model on their device.
use crate::{asr::{self, AUTO, Transcript, Word}, llm::{OPENROUTER, agent, explain, list, num}, tr, wav};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::time::Duration;

const SR: f32 = 16_000.0;
/// OpenRouter gives a model 60 seconds and takes 25 MB, so long recordings go in pieces of this many seconds.
const LONGEST: f32 = 300.0;
/// Seconds of quiet that stay around speech: a voice can fade below what counts as speech.
const QUIET: f32 = 10.0;
/// Second lowest word error rate on Artificial Analysis (1.88%) at half the price of the lowest, and it knows Vietnamese.
const SUGGESTED: &str = "microsoft/mai-transcribe-2.5";

/// The chosen model, and what it can do besides writing down words.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Stt {
    pub model: String,
    /// How many names it can be told to listen for.
    pub terms: usize,
    /// It says when each word was spoken.
    pub times: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Voice {
    pub id: String,
    pub name: String,
    /// US dollars for an hour of speech. None: the price depends on how much text comes out.
    pub hour: Option<f64>,
    /// When OpenRouter added it, in seconds since 1970.
    pub made: u64,
    pub terms: usize,
    pub times: bool,
    pub best: bool,
}

/// `all` is OpenRouter's list of speech models, whose order is kept; `can` says what each of them takes.
fn read(all: &Value, can: &Value) -> Vec<Voice> {
    let nothing = Value::Null;
    all["data"].as_array().into_iter().flatten().filter_map(|m| {
        let id = m["id"].as_str()?;
        // batch answers take hours, "~" marks a moving alias
        if id.contains(":batch") || id.starts_with('~') {
            return None;
        }
        let (p, by_token) = (num(&m["pricing"]["prompt"])?, num(&m["pricing"]["completion"]).is_some_and(|c| c > 0.0));
        let able = can["data"].as_array().into_iter().flatten().find(|c| c["id"] == id).map_or(&nothing, |c| &c["output_modalities"][0]["supported_parameters"]);
        let takes = |v: &Value, x: &str| v.as_array().is_some_and(|a| a.iter().any(|y| y == x));
        let name = m["name"].as_str().unwrap_or(id);
        Some(Voice {
            id: id.into(),
            name: name.split_once(": ").map_or(name, |x| x.1).into(),
            // most prices are for a second, a few for an hour; no second costs a cent
            hour: (p >= 0.0 && !by_token).then_some(if p >= 0.01 { p } else { p * 3600.0 }),
            made: m["created"].as_u64().unwrap_or(0),
            terms: if able["keyterms"].is_object() { able["keyterms"]["max_items"].as_u64().unwrap_or(100) as usize } else { 0 },
            times: takes(&able["timestamp_granularities"]["items"]["values"], "word") && takes(&able["response_format"]["values"], "verbose_json"),
            best: id == SUGGESTED,
        })
    }).collect()
}

/// The speech models on OpenRouter, most used first.
pub fn voices() -> Result<Vec<Voice>, String> {
    let all = list("models?output_modalities=transcription&sort=most-popular")?;
    // without the second list the models still work, only without names and times
    let v = read(&all, &list("audio/transcriptions/models").unwrap_or_default());
    if v.is_empty() { Err(tr("OpenRouter sent an empty list.", "OpenRouter trả về danh sách trống.").into()) } else { Ok(v) }
}

#[derive(Clone, Debug)]
pub struct Client {
    pub base: String,
    pub key: String,
    pub stt: Stt,
}

struct Answer {
    text: String,
    times: Vec<(f32, f32)>,
}

impl Client {
    /// `paid` hears what OpenRouter charged for each piece, in US dollars, even if a later piece fails.
    pub fn transcribe(&self, audio: &[f32], want: &str, langs: &[String], hot: &[String], mut paid: impl FnMut(f64)) -> Result<Transcript, String> {
        let audio = &asr::level(audio)[..];
        let said = asr::speech(audio);
        let all = pieces(&said, audio.len() as f32 / SR);
        let known = match langs {
            _ if want != AUTO => Some(want),
            [one] => Some(one.as_str()),
            _ => None,
        };
        let mut words = vec![];
        for &(a, b) in &all {
            let data = STANDARD.encode(wav::bytes(&audio[(a * SR) as usize..((b * SR) as usize).min(audio.len())]));
            let mut r = self.send(&data, b - a, known, hot, &mut paid);
            if r.is_err() && all.len() > 1 {
                // one hiccup must not cost a whole meeting
                std::thread::sleep(Duration::from_secs(2));
                r = self.send(&data, b - a, known, hot, &mut paid);
            }
            let r = r?;
            let times: Vec<_> = r.times.iter().map(|(s, e)| (s + a, e + a)).collect();
            let mut here: Vec<_> = said.iter().map(|&(s, e)| (s.max(a), e.min(b))).filter(|(s, e)| e > s).collect();
            if here.is_empty() {
                here.push((a, b));
            }
            words.extend(place(&r.text, &times, &here));
        }
        asr::loudness(audio, &mut words);
        let mut t = Transcript { lang: String::new(), words };
        t.lang = known.map_or_else(|| tongue(&t.text(), langs).into(), String::from);
        Ok(t)
    }

    /// `full` also asks for everything the model says it can do.
    fn body(&self, data: &str, lang: Option<&str>, hot: &[String], full: bool) -> Value {
        let mut b = json!({"model": self.stt.model, "input_audio": {"data": data, "format": "wav"}});
        if !full {
            return b;
        }
        if let Some(l) = lang.filter(|l| l.len() == 2) {
            b["language"] = l.into();
        }
        // a name, not a sentence: some models refuse anything longer
        let names: Vec<&str> = hot.iter().map(|s| s.trim()).filter(|s| !s.is_empty() && s.chars().count() < 50 && s.split_whitespace().count() <= 5).collect();
        if self.stt.terms > 0 && !names.is_empty() {
            b["keyterms"] = json!(names[..names.len().min(self.stt.terms)]);
        } else if !names.is_empty() {
            // the others read names as what was said before; Groq takes 224 tokens of it
            let mut room = 300;
            b["prompt"] = names.into_iter().take_while(|n| { room -= n.chars().count() as i32 + 2; room >= 0 }).collect::<Vec<_>>().join(", ").into();
        }
        if self.stt.times {
            b["response_format"] = "verbose_json".into();
            b["timestamp_granularities"] = json!(["word"]);
        }
        b
    }

    fn send(&self, data: &str, secs: f32, lang: Option<&str>, hot: &[String], paid: &mut impl FnMut(f64)) -> Result<Answer, String> {
        let slow = || tr("OpenRouter took too long.", "OpenRouter trả lời quá chậm.");
        let post = |full: bool| {
            agent(Duration::from_secs_f32(20.0 + secs))
                .post(format!("{}/audio/transcriptions", self.base))
                .header("Authorization", format!("Bearer {}", self.key))
                .header("X-Title", "BlitzFlow")
                .send_json(self.body(data, lang, hot, full))
                .map_err(|e| if matches!(e, ureq::Error::Timeout(_)) { slow() } else { tr("Could not reach OpenRouter.", "Không kết nối được OpenRouter.") })
        };
        let mut r = post(true)?;
        if matches!(r.status().as_u16(), 400 | 422) {
            // names, times and the language only help; a model that refuses one of them still gets the speech
            r = post(false)?;
        }
        if r.status() != 200 {
            return Err(explain(r.status().as_u16(), OPENROUTER));
        }
        let v: Value = r.body_mut().read_json().map_err(|_| slow())?;
        if let Some(usd) = v["usage"]["cost"].as_f64() {
            paid(usd);
        }
        let text = v["text"].as_str().ok_or_else(|| explain(0, OPENROUTER))?.into();
        let times = v["words"].as_array().into_iter().flatten().filter_map(|w| Some((w["start"].as_f64()? as f32, w["end"].as_f64()? as f32))).collect();
        Ok(Answer { text, times })
    }
}

/// Cuts a recording of `secs` at its pauses. Long silences are left out: they cost money, and some models invent words for them.
fn pieces(said: &[(f32, f32)], secs: f32) -> Vec<(f32, f32)> {
    let Some(&(first, mut end)) = said.first() else { return vec![] };
    let (mut out, mut from) = (vec![], (first - QUIET).max(0.0));
    for &(a, b) in &said[1..] {
        if a - end > QUIET * 2.0 {
            out.push((from, end + QUIET));
            from = a - QUIET;
        } else if b - from > LONGEST {
            let cut = (end + a) / 2.0;
            out.push((from, cut));
            from = cut;
        }
        end = b;
    }
    out.push((from, (end + QUIET).min(secs)));
    // music has no pauses
    out.into_iter().flat_map(|(a, b)| { let n = ((b - a) / (LONGEST + QUIET * 2.0)).ceil().max(1.0) as usize; let w = (b - a) / n as f32; (0..n).map(move |i| (a + w * i as f32, a + w * (i + 1) as f32)) }).collect()
}

/// Puts the words of `text` on the clock: at the times the model gave, or spread over the stretches where somebody spoke.
fn place(text: &str, times: &[(f32, f32)], said: &[(f32, f32)]) -> Vec<Word> {
    let all: Vec<&str> = text.split_whitespace().collect();
    let (n, m) = (all.len(), times.len());
    if m > 0 {
        // the model may count its words differently, "9 a.m." for one
        return all.iter().enumerate().map(|(i, t)| Word { t: t.to_string(), s: times[i * m / n].0, e: times[((i + 1) * m).div_ceil(n) - 1].1, v: 0.5 }).collect();
    }
    let long: f32 = said.iter().map(|(a, b)| b - a).sum();
    let signs: usize = all.iter().map(|w| w.chars().count() + 1).sum();
    // a moment of speech, and the end of the stretch it is in
    let at = |mut x: f32| {
        for &(a, b) in said {
            if x < b - a {
                return (a + x, b);
            }
            x -= b - a;
        }
        said.last().map_or((0.0, 0.0), |s| (s.1, s.1))
    };
    let mut before = 0;
    all.iter().map(|t| {
        let (s, stop) = at(long * before as f32 / signs as f32);
        before += t.chars().count() + 1;
        Word { t: t.to_string(), s, e: at(long * before as f32 / signs as f32).0.min(stop), v: 0.5 }
    }).collect()
}

/// The language of a text, as far as the rules for fillers need to know it. Empty: some other one.
fn tongue(text: &str, langs: &[String]) -> &'static str {
    const VI: &str = "ơưạảấầẩẫậắằẳẵặẹẻẽếềểễệỉịọỏốồổỗộớờởỡợụủứừửữựỳỵỷỹ";
    let two = langs.iter().all(|l| l == "vi" || l == "en");
    let low = text.to_lowercase();
    // other languages have these last five too
    if langs.iter().any(|l| l == "vi") && low.contains(|c: char| VI.contains(c) || two && "ăâđêô".contains(c)) { "vi" } else if two { "en" } else { "" }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::llm::tests::serve;
    fn client(base: String, terms: usize, times: bool) -> Client {
        Client { base, key: "k".into(), stt: Stt { model: "m".into(), terms, times } }
    }
    fn talk(secs: usize) -> Vec<f32> {
        (0..secs * 16_000).map(|i| if i % 16_000 < 11_200 { (i as f32 * 0.1).sin() * 0.3 } else { 0.0 }).collect()
    }
    fn s(l: &[&str]) -> Vec<String> {
        l.iter().map(|x| x.to_string()).collect()
    }
    #[test]
    fn reads_the_list() {
        let m = |id: &str, p: &str, c: &str| json!({"id": id, "name": format!("Co: {id}"), "created": 5, "pricing": {"prompt": p, "completion": c}});
        let all = json!({"data": [m("a/token", "0.00000125", "0.000005"), m("a/second", "0.0001", "0"), m("a/second:batch", "0.00005", "0"), m(SUGGESTED, "0.1", "0"), m("a/gift:free", "0", "0")]});
        let can = json!({"data": [{"id": SUGGESTED, "output_modalities": [{"supported_parameters": {"response_format": {"values": ["json", "verbose_json"]}, "timestamp_granularities": {"items": {"values": ["word", "segment"]}}, "keyterms": {"max_items": 1000}}}]}, {"id": "a/second", "output_modalities": [{"supported_parameters": {"response_format": {"values": ["json"]}}}]}]});
        let v = read(&all, &can);
        assert_eq!(v.iter().map(|v| v.id.as_str()).collect::<Vec<_>>(), ["a/token", "a/second", SUGGESTED, "a/gift:free"]);
        assert_eq!((v[0].hour, v[2].hour, v[3].hour), (None, Some(0.1), Some(0.0)));
        assert!((v[1].hour.unwrap() - 0.36).abs() < 1e-9 && v[1].name == "a/second" && v[1].terms == 0 && !v[1].times);
        assert!(v[2].best && v[2].terms == 1000 && v[2].times);
        assert!(read(&Value::Null, &Value::Null).is_empty());
    }
    #[test]
    fn long_recordings_go_in_pieces_without_the_silence() {
        assert_eq!(pieces(&[(1.0, 4.0), (5.0, 8.0)], 9.0), [(0.0, 9.0)]);
        assert_eq!(pieces(&[(30.0, 40.0), (100.0, 110.0)], 115.0), [(20.0, 50.0), (90.0, 115.0)]);
        let p = pieces(&(0..100).map(|i| (i as f32 * 10.0, i as f32 * 10.0 + 8.0)).collect::<Vec<_>>(), 1000.0);
        assert!(p.iter().all(|(a, b)| b - a <= LONGEST) && p.windows(2).all(|w| w[0].1 == w[1].0) && p[0].1 % 10.0 == 9.0, "{p:?}");
        assert_eq!((p[0].0, p[p.len() - 1].1), (0.0, 1000.0));
        assert_eq!(pieces(&[(0.0, 900.0)], 900.0).len(), 3);
        assert!(pieces(&[], 60.0).is_empty());
    }
    #[test]
    fn words_get_their_times() {
        let t = |w: Vec<Word>| w.into_iter().map(|w| (w.s, w.e)).collect::<Vec<_>>();
        assert_eq!(t(place("a b", &[(1.0, 2.0), (3.0, 4.0)], &[])), [(1.0, 2.0), (3.0, 4.0)]);
        assert_eq!(t(place("a b", &[(1.0, 2.0), (3.0, 4.0), (5.0, 6.0)], &[])), [(1.0, 4.0), (3.0, 6.0)]);
        assert_eq!(t(place("a b c", &[(1.0, 2.0)], &[])), [(1.0, 2.0); 3]);
        // no word lies over the pause
        assert_eq!(t(place("a b c d", &[], &[(0.0, 2.0), (10.0, 12.0)])), [(0.0, 1.0), (1.0, 2.0), (10.0, 11.0), (11.0, 12.0)]);
        assert!(place(" ", &[], &[(0.0, 1.0)]).is_empty() && place("", &[(0.0, 1.0)], &[]).is_empty());
    }
    #[test]
    fn asks_only_for_what_the_model_can_do() {
        let hot = s(&["GitHub", " ", "a name that is much too long to be one"]);
        let b = client(String::new(), 1, true).body("AA", Some("vi"), &hot, true);
        assert_eq!(b, json!({"model": "m", "input_audio": {"data": "AA", "format": "wav"}, "language": "vi", "keyterms": ["GitHub"], "response_format": "verbose_json", "timestamp_granularities": ["word"]}));
        let b = client(String::new(), 0, false).body("AA", Some("ku-Kurmanji"), &hot, true);
        assert_eq!(b, json!({"model": "m", "input_audio": {"data": "AA", "format": "wav"}, "prompt": "GitHub"}));
        assert_eq!(client(String::new(), 9, true).body("AA", Some("vi"), &hot, false), json!({"model": "m", "input_audio": {"data": "AA", "format": "wav"}}));
        let many: Vec<String> = (0..200).map(|i| format!("Name{i}")).collect();
        assert!(client(String::new(), 0, false).body("", None, &many, true)["prompt"].as_str().unwrap().len() <= 300);
    }
    #[test]
    fn turns_an_answer_into_words_and_counts_the_cost() {
        let mut usd = 0.0;
        let base = serve(200, r#"{"text":" Hôm nay trời đẹp. ","words":[{"word":"Hôm","start":0.1,"end":0.3}],"usage":{"cost":0.00012}}"#, 0);
        let t = client(base, 0, true).transcribe(&talk(3), AUTO, &s(&["vi", "en"]), &[], |x| usd += x).unwrap();
        assert_eq!((t.text().as_str(), t.lang.as_str(), usd), ("Hôm nay trời đẹp.", "vi", 0.00012));
        // silence is not sent at all
        let t = client("http://127.0.0.1:1".into(), 0, false).transcribe(&[0.0; 32_000], "en", &s(&["en"]), &[], |_| panic!()).unwrap();
        assert!(t.words.is_empty());
    }
    #[test]
    fn every_failure_is_an_error_in_plain_words() {
        let go = |base: String| client(base, 0, false).transcribe(&talk(2), "en", &s(&["en"]), &[], |_| ());
        assert!(go(serve(401, "{}", 0)).unwrap_err().contains("key"));
        assert!(go(serve(402, "{}", 0)).unwrap_err().contains("credit"));
        assert!(go(serve(200, "<html>", 0)).is_err());
        assert!(go(serve(200, r#"{"error":{"message":"x"}}"#, 0)).is_err());
        assert!(go("http://127.0.0.1:1".into()).unwrap_err().contains("reach"));
    }
    #[test]
    fn knows_the_two_languages_with_rules() {
        assert_eq!(tongue("Gặp nhau nhé", &s(&["vi", "en", "fr"])), "vi");
        assert_eq!(tongue("Em đi Lâm", &s(&["vi", "en"])), "vi");
        assert_eq!(tongue("See you", &s(&["en", "vi"])), "en");
        assert_eq!(tongue("Um dia você", &s(&["en", "vi", "pt"])), "");
    }
}
