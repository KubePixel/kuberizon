//! What a jar says of the game and loader it was made for, from its metadata
//! files alone (never its code): the `minecraft` dependency's version range in
//! `neoforge.mods.toml` / `mods.toml` / `fabric.mod.json` / `quilt.mod.json`,
//! else the oldest format its `pack.mcmeta` names (`pack_format`, `min_format`,
//! `supported_formats`), else (Forge `javafml` only) the FML `loaderVersion`. The result is
//! the *oldest* Minecraft version the jar targets.
use std::fmt;

/// A Minecraft release: `1.20.1` is `(1, 20, 1)`, `26.3` is `(26, 3, 0)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Mc(pub u32, pub u32, pub u32);

impl Mc {
    pub const fn new(a: u32, b: u32, c: u32) -> Mc {
        Mc(a, b, c)
    }

    /// `1.20.1`, `26.3`; `None` for anything that is no release number.
    pub fn parse(s: &str) -> Option<Mc> {
        let mut it = s.trim().split('.');
        let a: u32 = it.next()?.parse().ok()?;
        let b: u32 = it.next()?.parse().ok()?;
        let c: u32 = match it.next() {
            Some(c) => c.parse().ok()?,
            None => 0,
        };
        // 1.x releases and the 26+ year releases; `1.2.3.4` and `7.1` are other things.
        ((a == 1 && b >= 7) || a >= 26).then_some(Mc(a, b, c))
    }

    /// Whether Horizon ports mods made for this version. 1.20 and 1.20.1 share a
    /// pack format (15) and every data format, so both count.
    pub fn supported(self) -> bool {
        self >= Mc(1, 20, 0)
    }
}

impl fmt::Display for Mc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.2 == 0 {
            write!(f, "{}.{}", self.0, self.1)
        } else {
            write!(f, "{}.{}.{}", self.0, self.1, self.2)
        }
    }
}

/// The loader a jar is made for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Flavor {
    #[default]
    Unknown,
    Forge,
    NeoForge,
    Fabric,
    Quilt,
}

impl Flavor {
    pub fn name(self) -> &'static str {
        match self {
            Flavor::Unknown => "",
            Flavor::Forge => "forge",
            Flavor::NeoForge => "neoforge",
            Flavor::Fabric => "fabric",
            Flavor::Quilt => "quilt",
        }
    }

    pub fn from_name(s: &str) -> Flavor {
        match s {
            "forge" => Flavor::Forge,
            "neoforge" => Flavor::NeoForge,
            "fabric" => Flavor::Fabric,
            "quilt" => Flavor::Quilt,
            _ => Flavor::Unknown,
        }
    }
}

/// The oldest release a version range names: `[1.20.1,1.21)` is 1.20.1,
/// `>=1.20 <1.21` and `~1.20.x` are 1.20. Ranges may be Maven (`[a,b)`), npm-like
/// (Fabric) or a plain version.
pub fn oldest_in_range(range: &str) -> Option<Mc> {
    range
        .split(|c: char| !(c.is_ascii_digit() || c == '.'))
        .filter_map(|t| Mc::parse(t.trim_matches('.')))
        .min()
}

/// FML major versions of Forge (`loaderVersion = "[47,)"`) and the release each came with.
const FML: [(u32, Mc); 18] = [
    (32, Mc(1, 15, 0)),
    (34, Mc(1, 16, 1)),
    (36, Mc(1, 16, 5)),
    (37, Mc(1, 17, 0)),
    (38, Mc(1, 17, 1)),
    (39, Mc(1, 18, 0)),
    (40, Mc(1, 18, 2)),
    (41, Mc(1, 19, 0)),
    (43, Mc(1, 19, 2)),
    (44, Mc(1, 19, 3)),
    (45, Mc(1, 19, 4)),
    (46, Mc(1, 20, 0)),
    (47, Mc(1, 20, 1)),
    (48, Mc(1, 20, 2)),
    (49, Mc(1, 20, 4)),
    (50, Mc(1, 20, 6)),
    (51, Mc(1, 21, 0)),
    (52, Mc(1, 21, 1)),
];

/// The release a Forge `loaderVersion` range starts at.
fn from_loader_version(range: &str) -> Option<Mc> {
    let major: u32 = range
        .split(|c: char| !c.is_ascii_digit())
        .find(|t| !t.is_empty())?
        .parse()
        .ok()?;
    FML.iter().find(|(m, _)| *m == major).map(|(_, v)| *v)
}

/// Data pack formats (the page "Pack format" of minecraft.wiki), with the release each started at.
const DATA_FORMATS: [(u32, Mc); 14] = [
    (10, Mc(1, 19, 0)),
    (12, Mc(1, 19, 4)),
    (15, Mc(1, 20, 0)),
    (18, Mc(1, 20, 2)),
    (26, Mc(1, 20, 3)),
    (41, Mc(1, 20, 5)),
    (48, Mc(1, 21, 0)),
    (57, Mc(1, 21, 2)),
    (61, Mc(1, 21, 4)),
    (71, Mc(1, 21, 5)),
    (80, Mc(1, 21, 6)),
    (81, Mc(1, 21, 7)),
    (88, Mc(1, 21, 9)),
    (94, Mc(1, 21, 11)),
];

/// Resource pack formats, likewise.
const RESOURCE_FORMATS: [(u32, Mc); 13] = [
    (9, Mc(1, 19, 0)),
    (13, Mc(1, 19, 4)),
    (15, Mc(1, 20, 0)),
    (18, Mc(1, 20, 2)),
    (22, Mc(1, 20, 3)),
    (32, Mc(1, 20, 5)),
    (34, Mc(1, 21, 0)),
    (42, Mc(1, 21, 2)),
    (46, Mc(1, 21, 4)),
    (55, Mc(1, 21, 5)),
    (63, Mc(1, 21, 6)),
    (64, Mc(1, 21, 7)),
    (69, Mc(1, 21, 9)),
];

/// The release a `pack.mcmeta` `pack_format` names. A mod's one number is both its data and
/// its resource pack's format, so an exact match in either table decides (the older, when
/// they differ); a number in neither is placed by the data table.
pub fn from_pack_format(n: u32) -> Option<Mc> {
    let exact = [&DATA_FORMATS[..], &RESOURCE_FORMATS[..]]
        .iter()
        .filter_map(|t| t.iter().find(|(f, _)| *f == n).map(|(_, v)| *v))
        .min();
    exact.or_else(|| {
        DATA_FORMATS
            .iter()
            .rev()
            .find(|(f, _)| *f <= n)
            .map(|(_, v)| *v)
    })
}

/// The metadata files of a jar, as text.
#[derive(Default)]
pub struct Metadata<'a> {
    pub neoforge_toml: Option<&'a str>,
    pub mods_toml: Option<&'a str>,
    pub fabric_json: Option<&'a str>,
    pub quilt_json: Option<&'a str>,
    pub pack_mcmeta: Option<&'a str>,
}

/// The oldest pack format a `pack.mcmeta` accepts: the least of `pack_format`, `min_format`
/// (a number or `[major, minor]`, 1.21.9 on) and the low end of `supported_formats` (a number,
/// `[min, max]` or `{"min_inclusive", "max_inclusive"}`).
fn oldest_pack_format(pack: &serde_json::Value) -> Option<u32> {
    let major = |v: &serde_json::Value| v.as_u64().or_else(|| v.get(0)?.as_u64());
    let supported = &pack["supported_formats"];
    [
        pack["pack_format"].as_u64(),
        major(&pack["min_format"]),
        supported
            .as_u64()
            .or_else(|| supported.get(0)?.as_u64())
            .or_else(|| supported["min_inclusive"].as_u64()),
    ]
    .into_iter()
    .flatten()
    .min()
    .and_then(|n| u32::try_from(n).ok())
}

/// A `mods.toml`'s `minecraft` dependency range, its FML `loaderVersion` (none for another
/// `modLoader`: `lowcodefml`'s range is its own version, no Minecraft release) and the mod ids
/// it depends on.
fn read_toml(text: &str) -> (Option<String>, Option<String>, Vec<String>) {
    let Ok(doc) = toml::from_str::<toml::Table>(text) else {
        return (None, None, Vec::new());
    };
    let (mut minecraft, mut deps) = (None, Vec::new());
    for list in doc
        .get("dependencies")
        .and_then(|d| d.as_table())
        .into_iter()
        .flat_map(|t| t.values())
        .filter_map(|v| v.as_array())
    {
        for d in list.iter().filter_map(|d| d.as_table()) {
            let id = d.get("modId").and_then(|v| v.as_str()).unwrap_or("");
            if id == "minecraft" && minecraft.is_none() {
                minecraft = d
                    .get("versionRange")
                    .and_then(|v| v.as_str())
                    .map(str::to_owned);
            }
            deps.push(id.to_owned());
        }
    }
    let javafml = doc
        .get("modLoader")
        .and_then(|v| v.as_str())
        .is_none_or(|l| l == "javafml");
    let loader = doc
        .get("loaderVersion")
        .and_then(|v| v.as_str())
        .filter(|_| javafml)
        .map(str::to_owned);
    (minecraft, loader, deps)
}

/// A JSON dependency (`"minecraft": ">=1.20"` or a list of ranges) as one string.
fn json_range(v: &serde_json::Value) -> Option<String> {
    match v {
        serde_json::Value::String(s) => Some(s.clone()),
        serde_json::Value::Array(a) => Some(
            a.iter()
                .filter_map(|x| x.as_str().or_else(|| x["versions"].as_str()))
                .collect::<Vec<_>>()
                .join(" "),
        ),
        serde_json::Value::Object(o) => o.get("versions").and_then(json_range),
        _ => None,
    }
}

/// The loader a jar is made for and the oldest Minecraft version it targets.
pub fn detect(m: &Metadata) -> (Flavor, Option<Mc>) {
    let mut flavor = Flavor::Unknown;
    let mut mc = None;
    let mut forge_fml = None;
    if let Some(t) = m.neoforge_toml {
        flavor = Flavor::NeoForge;
        mc = read_toml(t).0.as_deref().and_then(oldest_in_range);
    }
    if let Some(t) = m.mods_toml {
        let (range, loader, deps) = read_toml(t);
        // NeoForge 20.2 to 20.4 kept `mods.toml`; its jars depend on `neoforge`, Forge's on `forge`.
        let has = |id: &str| deps.iter().any(|d| d == id);
        let this = if has("neoforge") && !has("forge") {
            Flavor::NeoForge
        } else {
            Flavor::Forge
        };
        if flavor == Flavor::Unknown {
            flavor = this;
        }
        mc = mc.or_else(|| range.as_deref().and_then(oldest_in_range));
        if this == Flavor::Forge {
            forge_fml = loader;
        }
    }
    if let Some(t) = m.quilt_json
        && flavor == Flavor::Unknown
    {
        flavor = Flavor::Quilt;
        let v: serde_json::Value = serde_json::from_str(t).unwrap_or_default();
        let deps = v["quilt_loader"]["depends"]
            .as_array()
            .into_iter()
            .flatten();
        let minecraft = deps.into_iter().find(|d| d["id"] == "minecraft");
        mc = mc.or_else(|| {
            minecraft
                .and_then(|d| json_range(&d["versions"]))
                .as_deref()
                .and_then(oldest_in_range)
        });
    }
    if let Some(t) = m.fabric_json
        && flavor == Flavor::Unknown
    {
        flavor = Flavor::Fabric;
        let v: serde_json::Value = serde_json::from_str(t).unwrap_or_default();
        mc = mc.or_else(|| {
            json_range(&v["depends"]["minecraft"])
                .as_deref()
                .and_then(oldest_in_range)
        });
    }
    if mc.is_none()
        && let Some(t) = m.pack_mcmeta
        && let Ok(v) = serde_json::from_str::<serde_json::Value>(t)
    {
        mc = oldest_pack_format(&v["pack"]).and_then(from_pack_format);
    }
    if mc.is_none() {
        mc = forge_fml.as_deref().and_then(from_loader_version);
    }
    (flavor, mc)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FORGE_1_20_1: &str = r#"
modLoader = "javafml"
loaderVersion = "[47,)"
license = "MIT"
[[mods]]
modId = "ruby"
[[dependencies.ruby]]
modId = "forge"
mandatory = true
versionRange = "[47.1.0,)"
[[dependencies.ruby]]
modId = "minecraft"
mandatory = true
versionRange = "[1.20.1,1.21)"
"#;

    #[test]
    fn versions_parse_and_order() {
        assert_eq!(Mc::parse("1.20.1"), Some(Mc(1, 20, 1)));
        assert_eq!(Mc::parse("26.3"), Some(Mc(26, 3, 0)));
        assert_eq!(Mc::parse("47"), None);
        assert_eq!(Mc::parse("2.1"), None);
        assert!(Mc(1, 21, 11) < Mc(26, 1, 0));
        assert_eq!(Mc(1, 20, 1).to_string(), "1.20.1");
        assert_eq!(Mc(26, 3, 0).to_string(), "26.3");
        assert!(Mc(1, 20, 0).supported() && !Mc(1, 19, 4).supported());
    }

    #[test]
    fn ranges_name_their_oldest_release() {
        for (range, want) in [
            ("[1.20.1,1.21)", Mc(1, 20, 1)),
            ("[1.20.1]", Mc(1, 20, 1)),
            ("[1.21,)", Mc(1, 21, 0)),
            (">=1.20 <1.21", Mc(1, 20, 0)),
            ("~1.20.x", Mc(1, 20, 0)),
            ("1.19.2", Mc(1, 19, 2)),
            ("[26.1,)", Mc(26, 1, 0)),
            ("[1.20.6,1.21.2)", Mc(1, 20, 6)),
        ] {
            assert_eq!(oldest_in_range(range), Some(want), "{range}");
        }
        assert_eq!(oldest_in_range("*"), None);
        assert_eq!(oldest_in_range("[47,)"), None);
    }

    #[test]
    fn forge_and_neoforge_are_told_apart() {
        let m = Metadata {
            mods_toml: Some(FORGE_1_20_1),
            ..Default::default()
        };
        assert_eq!(detect(&m), (Flavor::Forge, Some(Mc(1, 20, 1))));
        // NeoForge 20.4 still wrote `mods.toml`, depending on `neoforge`.
        let neo = FORGE_1_20_1
            .replace("modId = \"forge\"", "modId = \"neoforge\"")
            .replace("[1.20.1,1.21)", "[1.20.4,1.20.5)");
        let m = Metadata {
            mods_toml: Some(&neo),
            ..Default::default()
        };
        assert_eq!(detect(&m), (Flavor::NeoForge, Some(Mc(1, 20, 4))));
        let m = Metadata {
            neoforge_toml: Some(
                "[[mods]]\nmodId=\"a\"\n[[dependencies.a]]\nmodId=\"minecraft\"\ntype=\"required\"\nversionRange=\"[1.21.1]\"",
            ),
            ..Default::default()
        };
        assert_eq!(detect(&m), (Flavor::NeoForge, Some(Mc(1, 21, 1))));
        // Both files, as a jar for both loaders: the NeoForge one decides.
        let m = Metadata {
            neoforge_toml: m.neoforge_toml,
            mods_toml: Some(FORGE_1_20_1),
            ..Default::default()
        };
        assert_eq!(detect(&m), (Flavor::NeoForge, Some(Mc(1, 21, 1))));
    }

    #[test]
    fn fabric_quilt_and_fallbacks() {
        let fabric = r#"{"id":"a","depends":{"minecraft":["~1.20.1"],"fabricloader":">=0.14"}}"#;
        let m = Metadata {
            fabric_json: Some(fabric),
            ..Default::default()
        };
        assert_eq!(detect(&m), (Flavor::Fabric, Some(Mc(1, 20, 1))));
        let quilt = r#"{"quilt_loader":{"depends":[{"id":"minecraft","versions":">=1.20.2"}]}}"#;
        let m = Metadata {
            quilt_json: Some(quilt),
            ..Default::default()
        };
        assert_eq!(detect(&m), (Flavor::Quilt, Some(Mc(1, 20, 2))));
        // No range: the pack format, then Forge's loader version.
        let m = Metadata {
            pack_mcmeta: Some(r#"{"pack":{"pack_format":15}}"#),
            mods_toml: Some("[[mods]]\nmodId=\"a\"\nloaderVersion=\"[40,)\""),
            ..Default::default()
        };
        assert_eq!(detect(&m), (Flavor::Forge, Some(Mc(1, 20, 0))));
        let m = Metadata {
            mods_toml: Some("loaderVersion=\"[47,)\"\n[[mods]]\nmodId=\"a\""),
            ..Default::default()
        };
        assert_eq!(detect(&m), (Flavor::Forge, Some(Mc(1, 20, 1))));
        let m = Metadata {
            mods_toml: Some("loaderVersion=\"[40,)\"\n[[mods]]\nmodId=\"a\""),
            ..Default::default()
        };
        assert_eq!(detect(&m), (Flavor::Forge, Some(Mc(1, 18, 2))));
        assert_eq!(detect(&Metadata::default()), (Flavor::Unknown, None));
    }

    #[test]
    fn a_data_pack_jar_dates_from_its_pack_formats_not_its_lowcode_loader() {
        let lowcode = "modLoader=\"lowcodefml\"\nloaderVersion=\"[40,)\"\n[[mods]]\nmodId=\"a\"";
        let only_toml = Metadata {
            mods_toml: Some(lowcode),
            ..Default::default()
        };
        assert_eq!(detect(&only_toml), (Flavor::Forge, None));
        for (mcmeta, want) in [
            (
                r#"{"pack":{"min_format":[88,0],"max_format":94}}"#,
                Mc(1, 21, 9),
            ),
            (
                r#"{"pack":{"min_format":94,"max_format":[101,1]}}"#,
                Mc(1, 21, 11),
            ),
            (
                r#"{"pack":{"pack_format":48,"supported_formats":[41,48]}}"#,
                Mc(1, 20, 5),
            ),
            (
                r#"{"pack":{"pack_format":48,"supported_formats":{"min_inclusive":15,"max_inclusive":48}}}"#,
                Mc(1, 20, 0),
            ),
            (
                r#"{"pack":{"pack_format":61,"supported_formats":57}}"#,
                Mc(1, 21, 2),
            ),
        ] {
            let m = Metadata {
                mods_toml: Some(lowcode),
                pack_mcmeta: Some(mcmeta),
                ..Default::default()
            };
            assert_eq!(detect(&m), (Flavor::Forge, Some(want)), "{mcmeta}");
        }
    }

    #[test]
    fn pack_formats_follow_the_wiki_tables() {
        for (n, want) in [
            (15, Mc(1, 20, 0)),
            (18, Mc(1, 20, 2)),
            (22, Mc(1, 20, 3)),
            (26, Mc(1, 20, 3)),
            (34, Mc(1, 21, 0)),
            (48, Mc(1, 21, 0)),
            (61, Mc(1, 21, 4)),
            (46, Mc(1, 21, 4)),
        ] {
            assert_eq!(from_pack_format(n), Some(want), "{n}");
        }
        assert_eq!(from_pack_format(3), None);
    }
}
