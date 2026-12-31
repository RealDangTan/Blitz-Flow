//! The language is one switch for the whole program, so it is tested in a program of its own, in one go.
use blitz_core::{i18n, llm::{Task, explain, prompt}, meeting::Who, store::{Settings, Store}};

#[test]
fn both_languages_and_what_older_versions_left() {
    let dir = std::env::temp_dir().join(format!("blitz-language-{}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    let open = |settings: &str| {
        std::fs::write(dir.join("settings.json"), settings).unwrap();
        Store::open(&dir).unwrap()
    };
    let first = |s: &Settings| s.templates[0].name.clone();

    // new users: the language of the system
    for (system, ui, name) in [(false, "en", "Polish the text"), (true, "vi", "Trau chuốt")] {
        i18n::speak(system);
        std::fs::remove_file(dir.join("settings.json")).ok();
        let s = Store::open(&dir).unwrap().settings;
        assert_eq!((s.ui.as_str(), first(&s).as_str(), i18n::vi()), (ui, name, system));
    }
    // up to 0.1.5 there was only Vietnamese: who speaks it keeps it, on any system
    for (old, ui) in [(r#"{"welcomed":true,"langs":["en","vi"]}"#, "vi"), (r#"{"welcomed":true,"lang":"vi"}"#, "vi"), (r#"{"welcomed":true,"langs":["en","fr"]}"#, "en"), (r#"{"welcomed":true,"lang":"en"}"#, "en"), (r#"{"langs":["en"]}"#, "en")] {
        i18n::speak(false);
        assert_eq!(open(old).settings.ui, ui, "{old}");
        assert_eq!(i18n::vi(), ui == "vi", "{old}");
    }
    // a choice stands, whatever the system and the spoken languages are
    i18n::speak(true);
    assert_eq!(open(r#"{"ui":"en","welcomed":true,"langs":["en","vi"]}"#).settings.ui, "en");
    assert!(!i18n::vi());

    // switching takes along the templates nobody changed, and only those
    let mut s = open(r#"{"ui":"vi","templates":[{"name":"Trau chuốt","what":"Sửa câu cho gọn và đúng, giữ nguyên ý."},{"name":"Thành prompt","what":"của tôi"}]}"#).settings;
    assert!(explain(401).contains("Khóa") && prompt(&Task::Summary, "", &[]).0.contains(r#""who": "Bạn" or "Bên kia""#));
    s.ui = "en".into();
    s.speak();
    assert_eq!(s.templates.iter().map(|t| t.what.as_str()).collect::<Vec<_>>(), ["Make it clear, correct and concise. Keep the meaning.", "của tôi"]);
    assert!(explain(401).contains("key") && prompt(&Task::Summary, "", &[]).0.contains(r#""who": "You" or "Them""#));

    // meetings saved by an older version
    let todo = |who: &str| format!(r#"{{"text":"x","who":"{who}","done":true}}"#);
    let meeting = |title: &str, error: &str| format!(r#"{{"id":1,"title":"{title}","error":"{error}","todos":[{},{}]}}"#, todo("Bạn"), todo("Bên kia"));
    std::fs::write(dir.join("data.json"), format!(r#"{{"meetings":[{},{}]}}"#, meeting("Cuộc họp sáng", "Không nghe thấy ai nói."), meeting("Chốt giá", ""))).unwrap();
    let s = Store::open(&dir).unwrap();
    let m = &s.data.meetings;
    assert_eq!((m[0].title.as_str(), m[0].error.as_str(), m[1].title.as_str()), ("", "", "Chốt giá"));
    assert_eq!(m[0].todos.iter().map(|t| (t.who, t.done)).collect::<Vec<_>>(), [(Who::Me, true), (Who::Them, true)]);
    s.save_data().unwrap();
    assert_eq!(Store::open(&dir).unwrap().data.meetings[1].todos[1].who, Who::Them);
    // answers are understood in either language: it may be switched while the AI is still thinking
    let mut m = m[0].clone();
    m.apply(&serde_json::json!({"todos": [{"text": "a", "who": "Bên kia"}, {"text": "b", "who": "Them"}, {"text": "c", "who": "You"}]}));
    assert_eq!(m.todos.iter().map(|t| t.who).collect::<Vec<_>>(), [Who::Them, Who::Them, Who::Me]);
    std::fs::remove_dir_all(dir).ok();
}
