<div align="center">

<img src="docs/anh/cover.webp" alt="BlitzFlow. Hold a key. Talk. Let go, and it's typed. Speech to text on your own device, no internet needed." width="100%">

**See how BlitzFlow turns speech into text** · 48 seconds · English · Sound on

https://github.com/user-attachments/assets/f39597f6-2a12-4c31-9e41-a6244f88f7a9

[![GitHub Sponsors](https://img.shields.io/badge/GitHub%20Sponsors-ea4aaa?style=for-the-badge&logo=githubsponsors&logoColor=white)](https://github.com/sponsors/RealDangTan)
[![Buy me a coffee](https://img.shields.io/badge/Buy%20me%20a%20coffee-ffdd00?style=for-the-badge&logo=buymeacoffee&logoColor=black)](https://buymeacoffee.com/ledangtan53)
[![VietQR](https://img.shields.io/badge/VietQR-Techcombank-e2231a?style=for-the-badge)](#support-the-project)

[![Latest version](https://img.shields.io/github/v/release/RealDangTan/Blitz-Flow?style=flat-square&label=download&labelColor=06302a&color=ffe23d)](https://github.com/RealDangTan/Blitz-Flow/releases)
[![Your voice stays on your device](https://img.shields.io/badge/your%20voice-stays%20on%20device-9ad9c2?style=flat-square&labelColor=06302a)](#privacy)
[![74 languages](https://img.shields.io/badge/languages-74-f3f6ec?style=flat-square&labelColor=06302a)](#74-languages)
[![Written in Rust](https://img.shields.io/badge/written%20in-Rust-ff7a5b?style=flat-square&labelColor=06302a)](#under-the-hood)

**[Download](#download)** · **[Clean-up](#talk-the-way-you-talk)** · **[Languages](#74-languages)** · **[Floating button](#a-small-button-at-the-edge-of-your-screen)** · **[Audio files](#audio-files)** · **[Meetings](#meetings)** · **[AI](#ai-only-if-you-want-it)** · **[Phone](#on-your-phone)** · **[Shortcuts](#shortcuts)** · **[Privacy](#privacy)** · **[Under the hood](#under-the-hood)**

</div>

BlitzFlow lets you talk instead of type. Put the cursor in any text box, hold a key (`Caps Lock` on Windows), speak, and let go. Your words appear right there, with the "ums" gone. Speech is recognized on your own computer or phone, so it works offline and your recordings stay on the device.

**[Get it free for Windows, Android, macOS and Linux](#download)**

<img src="docs/anh/demo.webp" alt="Hold Caps Lock and say: Um, let's ship it on Friday, I mean Monday. Let go, and the chat box reads: Let's ship it on Monday." width="100%">

## Support the project

<table>
<tr>
<td valign="top">

BlitzFlow is free, and every feature stays the same whether or not you donate. If it saves your hands some typing, you can:

- **Anywhere in the world:** [buy me a coffee](https://buymeacoffee.com/ledangtan53) or [sponsor me on GitHub](https://github.com/sponsors/RealDangTan).
- **In Vietnam:** scan the VietQR code with your banking app and enter any amount. It goes to Techcombank, account number `8383838354`.

A star on this repository helps too.

</td>
<td width="190" align="center">
<img src="docs/anh/vietqr.png" alt="VietQR code for a transfer to Techcombank, account number 8383838354" width="170">
</td>
</tr>
</table>

## Download

**[Open the releases page](https://github.com/RealDangTan/Blitz-Flow/releases)** and pick the file for your device:

| Your device | File | Size | The first time you open it |
|---|---|---|---|
| **Windows** 10, 11 | `BlitzFlow_…_x64-setup.exe` | 40 MB | Windows warns about an unknown app: click **More info**, then **Run anyway** |
| **Android** 8 or later | `BlitzFlow-android-arm64.apk` | 47 MB | Allow installs from this source, open the app, then turn on **Microphone** and **Accessibility** |
| **macOS** 12 or later | `BlitzFlow_…_universal.dmg` | 46 MB | In System Settings, Privacy & Security, click **Open Anyway**, then allow Microphone and Accessibility |
| **Linux** (X11) | `.deb` or `.AppImage` | 42 or 117 MB | Needs `xdotool`. Wayland blocks system-wide shortcuts, so some features are missing there |

English works as soon as you install. Most other languages are [one download each](#74-languages).

The menus are in English. Vietnamese is under Settings, App language.

## Talk the way you talk

Nobody speaks in finished sentences. BlitzFlow tidies up on your device, without any AI:

| You say | You get |
|---|---|
| Um, let's ship it on Friday, I mean Monday. | Let's ship it on Monday. |
| Let's meet at 2, no wait, 3 tomorrow, and uh, bring the report. | Let's meet at 3 tomorrow, and bring the report. |
| Send the draft tonight. Scratch that. Send it tomorrow morning. | Send it tomorrow morning. |
| I need three things. First, milk. Second, eggs. Third, bread. | I need three things.<br>1. Milk.<br>2. Eggs.<br>3. Bread. |

When it isn't sure, it keeps your words. "I mean what I say" stays exactly that.

These rules understand **English and Vietnamese**. In other languages you get the words as they were recognized, and your dictionary and snippets still apply.

> [!TIP]
> Correct yourself without stopping. After a long pause, BlitzFlow may end the sentence there and keep both versions.

<table>
<tr>
<td width="50%" valign="top">
<img src="docs/anh/raw.webp" alt="The original wording of a sentence, with louder words shown wider and bolder">
<h4>Your exact words are still there</h4>
See every word you said and play the recording back. The louder you said a word, the bolder it looks.
</td>
<td width="50%" valign="top">
<img src="docs/anh/detail.webp" alt="The same sentence after clean-up, in an editable text area">
<h4>Fix it once</h4>
Correct a misheard word and BlitzFlow offers to remember it, so it comes out right next time.
</td>
</tr>
<tr>
<td width="50%" valign="top">
<img src="docs/anh/words.webp" alt="The dictionary, pairing what is heard with what to write: GitHub, Kubernetes, Figma, Postgres">
<h4>Your own dictionary</h4>
Teach it names and jargon: what it hears on the left, what it should write on the right. That is how "get hub" becomes "GitHub".
</td>
<td width="50%" valign="top">
<img src="docs/anh/snippets.webp" alt="Three snippets: a home address, an email signature and free times for a meeting">
<h4>Snippets</h4>
Say "my address" and the whole address is typed. Good for email signatures and anything you repeat.
</td>
</tr>
</table>

## 74 languages

<table>
<tr>
<td width="50%" valign="top">
<img src="docs/anh/langs.webp" alt="The language list: English and Spanish in use, others ready to download">
<h4>Download only what you speak</h4>
English, Spanish, Italian and Portuguese come with the app. Other languages are downloads of 30 to 40 MB, and work offline from then on. Turn on more than one and BlitzFlow works out which one you are speaking.
</td>
<td width="50%" valign="top">
<img src="docs/anh/stats.webp" alt="Statistics: 15,720 words spoken, a 30-day calendar, speaking speed and streak">
<h4>See how much typing you skipped</h4>
Words spoken, speaking speed, your daily streak and the apps you talk to most, over the last 30 days.
</td>
</tr>
</table>

Each time you speak, BlitzFlow listens for one language. A foreign word in the middle of a sentence may be misheard, and the dictionary helps with the ones you use often.

<details>
<summary><b>All 74 languages</b></summary>
<br>

**Included:** English, Spanish, Italian, Portuguese.

**To download:** Afrikaans, Albanian, Amharic, Arabic, Armenian, Assamese, Azerbaijani, Bashkir, Belarusian, Bengali, Bosnian, Bulgarian, Burmese, Cantonese, Croatian, Czech, Danish, Dutch, Estonian, Finnish, French, Georgian, German, Greek, Gujarati, Hebrew, Hindi, Hungarian, Icelandic, Indonesian, Japanese, Kannada, Kazakh, Khmer, Korean, Kurdish (Kurmanji), Kurdish (Sorani), Kyrgyz, Lao, Latvian, Lithuanian, Macedonian, Malay, Malayalam, Mandarin Chinese, Marathi, Mongolian, Norwegian, Odia, Persian, Polish, Punjabi, Romanian, Russian, Serbian, Sinhala, Slovak, Slovenian, Swedish, Tajik, Tamil, Tatar, Telugu, Thai, Turkish, Turkmen, Ukrainian, Urdu, Uzbek, Vietnamese.

</details>

## A small button at the edge of your screen

<img src="docs/anh/dock.webp" alt="Six states of the floating button: tucked at the edge, listening, hands-free, writing, pasted, and a small panel that holds your text when you switch apps" width="100%">

On a computer, the button hides at one of the four edges of the screen and slides out when the pointer comes near. Drag it to move it to another edge. Whenever you see yellow, the microphone is on.

**Switching apps doesn't lose your text.** If you move away while speaking, or there is no text box to type into, your words wait in a small panel with a Copy button.

## Audio files

Already have a recording? Press the small file key next to **Hold to talk**, choose one or more files, and BlitzFlow writes down what was said. On a computer you can also drop files anywhere on the window. On Android you can start from the other end: press **Share** in your recorder, file manager or chat app and choose **BlitzFlow**.

- **Files it reads:** MP3, M4A, AAC, WAV, FLAC, OGG, Opus, AIFF, CAF and the sound of MP4, MOV, MKV and WebM videos. That covers voice memos, most chat apps and most phone recorders. AMR, WMA and surround sound are not supported.
- **Long recordings are fine.** You see how far it is, and can use BlitzFlow for other things meanwhile. Several files are done one after another.
- **Closing the app loses nothing.** BlitzFlow keeps its own copy until the text is there. Open the app again and it goes on where it stopped, at most a few minutes of the recording earlier.
- **Copy** gives you the plain text. The page also shows the time of each paragraph and, with AI turned on, a summary and a box for questions.
- **Who said what.** With AI turned on, a conversation is split by speaker, with a name or a role for each. The AI works this out from the words, not from the voices, so it can be wrong: tap a name to correct one line or rename the speaker. Recordings you already have get a button for it.

- **Hear it again.** Press play at the bottom of the page, or the time beside a paragraph to start right there. The line being said is marked.

The text is kept under Notes, Meetings. Your file is not changed. For playing, BlitzFlow keeps a small copy of its own, about 11 MB an hour, and deletes it after 7 days. Settings, Keep recordings, changes how long.

## Meetings

<table>
<tr>
<td width="50%" valign="top">
<img src="docs/anh/talk.webp" alt="A meeting transcript split into you and the other side, with times">
<h4>Who said what, and when</h4>
Press one button when the meeting starts. In an online meeting, BlitzFlow records your microphone and the sound of your computer separately, so it works with any meeting app. Then it turns both into a transcript.
</td>
<td width="50%" valign="top">
<img src="docs/anh/meeting.webp" alt="A meeting summary with a decision and a list of tasks">
<h4>Summary and to-dos</h4>
With AI turned on, you also get a summary, a list of who does what, and a box for asking questions about the meeting. A to-do can be edited, copied and, on Android, put in your calendar or sent to another app.
</td>
</tr>
</table>

**Everyone in one room?** Choose **In person** and only the microphone records.

**Missed something?** Play the meeting again, from the start or from any line of the transcript. The recording is kept for 7 days, or as long as you choose under Settings.

In an online meeting, BlitzFlow can tell you apart from the other side, but not the people on the other side from each other. In person and in audio files, the AI can sort the lines by speaker: it goes by what is said, not by the sound of the voices, so tap a name to correct it. If your system can't record its own sound, BlitzFlow says so when you start. Android only allows the microphone, so keep the phone close to whoever is speaking.

There is also a **Notes** tab for catching a quick thought.

## AI, only if you want it

Recognition, clean-up, the dictionary, snippets and meeting transcripts all work without AI, and **AI is off by default**. If you want more polished text, turn it on under Settings, AI, and choose where it comes from:

| | What you need | How it is paid |
|---|---|---|
| **Claude plan** (computers) | [Claude Code](https://claude.com/claude-code), installed and signed in | Counts toward your plan's limits |
| **Codex plan** (computers) | [Codex](https://openai.com/codex/), installed and signed in with ChatGPT | Counts toward your plan's limits |
| **API** (computers and Android) | A key from [OpenRouter](https://openrouter.ai) or any other service with an OpenAI-compatible API, or a model running on your own network | Billed by that service |

With a plan, BlitzFlow runs the program you already have and never sees your sign-in.

<table>
<tr>
<td width="50%" valign="top">
<img src="docs/anh/tones.webp" alt="A tone for each app: casual in Slack, polite in Gmail, normal elsewhere">
<h4>A tone for each app</h4>
Casual in Slack, polite in Gmail, normal everywhere else.
</td>
<td width="50%" valign="top">
<img src="docs/anh/templates.webp" alt="Rewrite templates on the keys Alt 1 to Alt 4">
<h4>Rewrite templates</h4>
On Windows, select text in any app and press <code>Alt 1</code> to polish it, <code>Alt 2</code> to turn it into a prompt, <code>Alt 3</code> to translate it into English, or add your own.
</td>
</tr>
</table>

- **No endless waiting.** If the AI hasn't answered in time, BlitzFlow types the version it cleaned up itself. An API gets 4 seconds, Claude 8 and Codex 10.
- **No surprise bills.** With OpenRouter, the AI cost screen shows what you spent today, this month and on each model.
- **Edit by voice.** Select some text, hold `Ctrl Win Alt` and say what to change.

### Larger speech models, if you prefer them

Under Settings, Speech recognition, you can let a model on OpenRouter turn your speech into text, billed to your own key. The list shows what an hour of speech costs. TinyASR then only steps in when OpenRouter can't be reached, and on Windows and Android you can delete it to free the space. Your recordings, meetings and audio files included, are sent to OpenRouter for as long as this is on.

## On your phone

<img src="docs/anh/phones.webp" alt="BlitzFlow on Android: today's history, the listening screen and statistics" width="100%">

On Android, tap a text box in any app and the BlitzFlow button appears next to your keyboard. Tap it to talk, tap again to finish. You keep the keyboard you already use.

<details>
<summary><b>Android says the Accessibility setting is restricted?</b></summary>
<br>

Open Settings, Apps, BlitzFlow, tap the three dots at the top, choose **Allow restricted settings**, then turn Accessibility on again.

</details>

## Shortcuts

| What it does | Windows | macOS | Linux |
|---|---|---|---|
| Talk while held, type on release | `Caps Lock` | `Option Space` | `F9` |
| Talk hands-free, press again to finish | Press `Caps Lock` twice, or `Ctrl Win Space` | Press `Option Space` twice, or `Ctrl Option Space` | Press `F9` twice, or `Ctrl Alt Space` |
| Type the last text again | `Alt Shift Z` | `Option Shift Z` | `Alt Shift Z` |
| Tell the AI what to do with the selected text | Hold `Ctrl Win Alt` | Hold `Option Shift Space` | Hold `Alt Shift Space` |
| Run a rewrite template on the selected text | `Alt 1` to `Alt 9` | | |

On Windows, a single press of `Caps Lock` still switches capitals on and off. While you are holding it, `Space` goes hands-free and `Esc` cancels. The first four shortcuts can be changed in Settings on Windows.

## Privacy

| Your data | Normally | With AI on | With speech recognition through OpenRouter |
|---|---|---|---|
| Your voice and recordings | Stay on your device, deleted after 7 days (you can change this) | Still stay on your device | Sent to OpenRouter and the company that runs the model you chose |
| The recognized text | Stays on your device until you delete it, or for as long as you choose | Sent for rewriting to the AI you chose: Claude, Codex or your API service | Comes back from OpenRouter |
| Your API keys | Not needed | Encrypted with your Windows account. On other systems, an unencrypted file in the app's private folder. Each key is only sent to its own service | The same |

BlitzFlow goes online to download languages, to check for updates and, if you turn them on, to use AI or speech recognition through OpenRouter. There is no BlitzFlow account, and it sends no information about you.

## Updates

Twice a day, BlitzFlow checks this repository's releases. A download is only installed if it matches the SHA-256 checksum published by GitHub.

- **Windows:** downloads in the background and installs once the window is closed and you have been away for 3 minutes. You can turn this off in Settings.
- **Android:** tells you about the new version, and you tap to update.
- **macOS and Linux:** tells you about the new version and opens the download page.

## Under the hood

About 6,500 lines of Rust, plus an interface in plain HTML, CSS and JavaScript. BlitzFlow is built with [Tauri 2](https://tauri.app) and recognizes speech with Telegram's [TinyASR](https://github.com/dkaraush/tinyasr).

```mermaid
flowchart LR
  subgraph device["Your device"]
    mic["Microphone<br/>or audio file"] --> asr["<b>TinyASR</b><br/>speech to words"]
    asr --> tidy["<b>Clean-up</b><br/>fillers, corrections, lists"]
    tidy --> words["<b>Dictionary, snippets</b>"]
    words --> type["<b>Typed</b> at your cursor"]
  end
  words -. "only if you turn it on" .-> ai["AI you choose<br/>Claude, Codex or an API"]
  ai -.-> type
```

| Folder | What's inside |
|---|---|
| [`crates/core`](crates/core) | Recognition, clean-up, shortcuts, button position, AI and storage. Doesn't depend on the operating system |
| [`app`](app) | The Tauri app: microphone, typing, windows. Android is in `app/gen/android` |
| [`ui`](ui) | The interface in plain HTML, CSS and JavaScript |
| [`vendor/tinyasr`](vendor/tinyasr) | TinyASR source code (Apache-2.0) |

[![Build](https://img.shields.io/github/actions/workflow/status/RealDangTan/Blitz-Flow/build.yml?branch=main&style=flat-square&label=build&labelColor=06302a)](https://github.com/RealDangTan/Blitz-Flow/actions/workflows/build.yml)

On every code push, GitHub Actions builds for all four systems, then opens the real app on Windows and on an Android emulator to test it.

<details>
<summary><b>Build it yourself</b></summary>
<br>

You need a current stable version of [Rust](https://rustup.rs).

```sh
sh models/get.sh                                          # download the models, about 45 MB
cargo install tauri-cli --locked
cargo tauri build --config app/tauri.desktop.json         # Windows, macOS, Linux
cd app && cargo tauri android build --apk --target aarch64
```

Tests: `cargo test --release -p blitz-core` and `node tests/ui/run.cjs`.

</details>

<details>
<summary><b>Release a new version</b></summary>
<br>

Change `version` in `app/Cargo.toml`, then go to Actions, build, Run workflow and set `release` to `v` followed by that version number.

Android only installs over an earlier version signed with the same key: add `ANDROID_KEYSTORE_BASE64` and `ANDROID_KEYSTORE_PASSWORD` under Settings, Secrets and variables, Actions.

</details>

## Credits

Speech recognition by Telegram's [TinyASR](https://github.com/dkaraush/tinyasr), [Apache-2.0](vendor/tinyasr/LICENSE). Audio files are read by [Symphonia](https://github.com/pdeljanov/Symphonia) and [symphonia-opus](https://github.com/jiztastamablastamarang/symphonia-opus), both MPL-2.0. Recordings are kept small by [opus-pure](https://github.com/stephenberry/opus-pure), BSD-3-Clause. App framework by [Tauri](https://tauri.app). The Archivo and Reddit Sans fonts are under the SIL OFL 1.1.

<sub>The names, sentences and numbers in the pictures are sample data. The animation at the top is an illustration.</sub>
