//! The languages. English comes with the app; every other model is fetched once, when somebody asks for its language.
use crate::{tr, update::{self, Found}};
use std::path::Path;

/// One fixed state of Telegram's page, so a file can never change under us.
const FROM: &str = "https://huggingface.co/TelegramMessenger/TinyASR/resolve/0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239/models";

pub struct Pack {
    /// Without ".tzf".
    pub file: &'static str,
    /// Of the compressed download.
    pub size: u64,
    pub sha256: &'static str,
    /// Only the languages this pack is used for: English is in several, and always taken from the first.
    pub langs: &'static [&'static str],
}

pub const BASE: &str = "en-es-it-pt";
#[rustfmt::skip]
pub const PACKS: &[Pack] = &[
    Pack { file: "en-es-it-pt", size: 32201841, sha256: "7f2dcfcf16abd076769291aff538afa48ae08697c1ec69b90c7b9896f28b2e20", langs: &["en", "es", "it", "pt"] },
    Pack { file: "vi", size: 36794068, sha256: "57435cb0ccc03aabd571b15fe550dcb5474f7abc75d4e7f541aaa7d5cf6d25fe", langs: &["vi"] },
    Pack { file: "am", size: 36730123, sha256: "51a75b6df8bdc1b1d220015c5a9849499dfe63b8e1c59b7e9d4fa5777f6bb827", langs: &["am"] },
    Pack { file: "ar", size: 31288180, sha256: "ab77dcb6a17fd2b4b0d0ecf1534f6b1147ab28dbabcd6e5a4c4340bdd5eeb4e3", langs: &["ar"] },
    Pack { file: "be", size: 36771925, sha256: "550c75a2e67f7d9a8f9a294a30d174ea3d4e6823035ce7905581f034c406f744", langs: &["be"] },
    Pack { file: "bg-sr-hr-bs-sl-mk", size: 36792910, sha256: "5a0818f88129b4ca15a6e5684901329a056661d9b8b8025d69ac8bb242d9d189", langs: &["bg", "sr", "hr", "bs", "sl", "mk"] },
    Pack { file: "bn", size: 35834382, sha256: "acf676cdf33b97072f83224a5af7af105f1a4d86d7e448b6a4afc5d387cba791", langs: &["bn"] },
    Pack { file: "el", size: 35845004, sha256: "d3f8672c1908d2bcc34c92ee33b32ea89deea0c0e94559b923d5b4a7f3cc2361", langs: &["el"] },
    Pack { file: "en-km", size: 30127841, sha256: "3c967ecf85208ef859f8610084df306b844f01a82f072aeda1413f960774d590", langs: &["km"] },
    Pack { file: "en-ru-uk", size: 33400935, sha256: "5215d4e6c90b9c119f1267862d83833ba5b6ea9c28c5df4ebefe4265e26f2f53", langs: &["ru", "uk"] },
    Pack { file: "fa", size: 35815690, sha256: "88dce8f9af55e337f325834222808017fe5764a35e5a8ac52375b4779808e71f", langs: &["fa"] },
    Pack { file: "fr-de", size: 32274593, sha256: "bad824503ae2250abab9004e36e863746e540209e01200a2294314e185a6b226", langs: &["fr", "de"] },
    Pack { file: "gu-bn-pa-si-or-as", size: 38290793, sha256: "5199fb8981ed019731d7baa1b078043607814b9c10ee76f0ef741a4583d9c83d", langs: &["gu", "pa", "si", "or", "as"] },
    Pack { file: "he", size: 37799563, sha256: "dcda824d137c690816796803af6dfccaab82beb3a1d9387e446803b12aa2d365", langs: &["he"] },
    Pack { file: "hi-mr-ur", size: 31845582, sha256: "e3e961db0dfb0fc7508b70015280a1e7aae97d5a458840ca08b7d475e59a94ed", langs: &["hi", "mr", "ur"] },
    Pack { file: "hu-fi-et", size: 37774766, sha256: "1a9748a89206e1dd0d34111d36e9c26e6ce81118da9258287601adcaaebca353", langs: &["hu", "fi", "et"] },
    Pack { file: "id-ms", size: 31307736, sha256: "5f4dc3a9a59b4ffbac3dfcef3cbd487c1859cb3967f38c1400e7a85230ae7eac", langs: &["id", "ms"] },
    Pack { file: "ja", size: 38764152, sha256: "a45ae9ceefd835f445129186d305162ee40a2c7603b2c8bd762e4a51cbb303d7", langs: &["ja"] },
    Pack { file: "ka-hy", size: 36813389, sha256: "28977ea8f4dae34968e1bc8f717dc8c34773fdbad97e5991c4fa369e22e5d73b", langs: &["ka", "hy"] },
    Pack { file: "kk-ky", size: 37766858, sha256: "9af0bc3bb49824d7c5e02a9f81118b19d5d8984af75479a8ab18e8e0ccc7bd12", langs: &["kk", "ky"] },
    Pack { file: "ko", size: 37771646, sha256: "90628502ceb88b0d06f7d47a0d01f2a2c5be7ff5df940050c8a58837396a24f0", langs: &["ko"] },
    Pack { file: "ku", size: 36787158, sha256: "142e1985f19571e75761fecd7d40d27d67f6c21090e4245cdebbb28205b08ae8", langs: &["ku-Kurmanji", "ku-Sorani"] },
    Pack { file: "lt-lv", size: 36807639, sha256: "908d833e27a77289c20ff114b9567e45836d33eb7b79af037df649906b7d6991", langs: &["lt", "lv"] },
    Pack { file: "mn", size: 36715471, sha256: "4ad0c074a4996f2e7de27a96504b5967fb53dc218b1c701c7c7b34d87f50f295", langs: &["mn"] },
    Pack { file: "my", size: 35838550, sha256: "d0deec7b8c745e5f66424c3b98e745d300b0c5f881372a040216dfcbdffda7ce", langs: &["my"] },
    Pack { file: "nl-sv-no-da-is-af", size: 38278216, sha256: "f3953e13b986071c11fc333ae6d9ca973fc0a67e9364fb5203e4ac7082e8d234", langs: &["nl", "sv", "no", "da", "is", "af"] },
    Pack { file: "pl-cs-sk", size: 31813763, sha256: "66ecf9a7b787e9dc77e8b1eb56357e38f309101ea8c531825b34961f8da891fd", langs: &["pl", "cs", "sk"] },
    Pack { file: "ro-sq", size: 36809390, sha256: "3ded1e7a2330cf38ebabbf1521d90f91ab6f3c32fbf01be009910fc190546d91", langs: &["ro", "sq"] },
    Pack { file: "ta-te-kn-ml", size: 38749394, sha256: "650a602c38c3472f0edc7aed79419fa059dc1b8887dc2e49e2333503add04853", langs: &["ta", "te", "kn", "ml"] },
    Pack { file: "tg", size: 36742394, sha256: "362f72d70df36b7c7dfeb78b440165d2c3035468dcb39eed0997aa371ebe2f69", langs: &["tg"] },
    Pack { file: "th-lo", size: 36804870, sha256: "0293cfe94a3a344c308365e348570427d6436f7bcc737da961d69eedc4c2b7d8", langs: &["th", "lo"] },
    Pack { file: "tk", size: 36778359, sha256: "17c8a03f92f6a80f3d20536fea81b685b8fe801f7b2226c767cf0f27fb27c967", langs: &["tk"] },
    Pack { file: "tr-az", size: 31313496, sha256: "8c24de3262e4615cb0734a32be7ebf9e48eaddf60d9a9bfd4f95d16bb0691a78", langs: &["tr", "az"] },
    Pack { file: "tt-ba", size: 37754681, sha256: "3417ec872ce7cd9fff0935534a01d788d05b66d5c3e1b6c84f2b46d020442052", langs: &["tt", "ba"] },
    Pack { file: "uz", size: 34192838, sha256: "28593eb4d94907077162a508c3953913e25ee1ae7e1c49888812e86e4a955546", langs: &["uz"] },
    Pack { file: "yue", size: 39728127, sha256: "8e7cce5aed5c546930259bb7f0eb5073b72194c2a403775b5b30e00c32fec29e", langs: &["yue"] },
    Pack { file: "zh", size: 37248428, sha256: "533cd1ccf30fc6f4e0308dfa81f80f0323bacc51a927c1850a24e7a8e176bb59", langs: &["zh"] },
];

/// What every language needs besides its own pack: the file, the size of its download, and its hash.
#[rustfmt::skip]
pub const SHARED: [(&str, u64, &str); 3] = [
    ("silero_vad.onnx", 1936861, "4f4fd094f7d05a852d037c5c190c91fd2c0b87047f4f788da63ad7322e7fbc13"),
    ("tinylid.bin", 3877996, "40237963d6012b31ac8a62a3efe887f0a1a1a07ed6dd99bf0b3e48b739029876"),
    ("tinypar.tpar", 714826, "cc84c450dd4e4fd84932e09f1e4154cced22ce2026a2e949d26ceeca072a4d50"),
];

impl Pack {
    pub fn name(&self) -> String {
        format!("{}.tzf", self.file)
    }
}

pub fn of(lang: &str) -> Option<&'static Pack> {
    PACKS.iter().find(|p| p.langs.contains(&lang))
}

/// Downloads a file into `dir`; it only appears there whole and checked.
pub fn fetch(name: &str, size: u64, sha256: &str, dir: &Path, tell: impl FnMut(u8)) -> Result<(), String> {
    let gz = dir.join(format!("{name}.gz"));
    let f = Found { version: String::new(), page: String::new(), url: format!("{FROM}/{name}.gz"), size, sha256: sha256.into() };
    let r = update::fetch(&f, &gz, tell).and_then(|_| unpack(&gz, &dir.join(name)).map_err(|e| tr!("Could not save the language ({e}).", "Không lưu được ngôn ngữ ({e}).")));
    std::fs::remove_file(&gz).ok();
    r
}

fn unpack(gz: &Path, to: &Path) -> std::io::Result<()> {
    let part = to.with_extension("new");
    let r = (|| {
        let mut out = std::fs::File::create(&part)?;
        std::io::copy(&mut flate2::read::GzDecoder::new(std::io::BufReader::new(std::fs::File::open(gz)?)), &mut out)?;
        out.sync_all()?;
        drop(out);
        std::fs::rename(&part, to)
    })();
    if r.is_err() {
        std::fs::remove_file(&part).ok();
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_language_has_one_pack() {
        let mut all: Vec<_> = PACKS.iter().flat_map(|p| p.langs).collect();
        let n = all.len();
        all.sort();
        all.dedup();
        assert_eq!(all.len(), n);
        assert_eq!((of("en").unwrap().file, of("vi").unwrap().file), (BASE, "vi"));
        assert!(of("xx").is_none() && PACKS.iter().map(|p| p.sha256).chain(SHARED.map(|s| s.2)).all(|h| h.len() == 64));
    }
    #[test]
    fn a_broken_archive_leaves_nothing() {
        let d = std::env::temp_dir().join(format!("blitz-packs-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("a.gz"), b"not gzip").unwrap();
        assert!(unpack(&d.join("a.gz"), &d.join("a.tzf")).is_err());
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1);
        std::fs::remove_dir_all(d).ok();
    }
}
