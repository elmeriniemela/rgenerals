//! INI::readLine / strtok cursor and INI::initFromINIMulti over generated tables.
//! Original source copyright Electronic Arts; see docs/LICENSE.md and docs/NOTICE.md.
use super::table::{self, MODULEINTERFACE_BODY, ModuleKind, Table};
use crate::ini::{
    self, COLON_SEPARATORS, DEFAULT_SEPARATORS, PERCENT_SEPARATORS, QUOTE_SEPARATORS,
};
use crate::{Error, Result};
use serde::Serialize;

pub const OBJECT_TABLE: &str = "ThingTemplate::s_objectFieldParseTable";
pub const RESKIN_TABLE: &str = "ThingTemplate::s_objectReskinFieldParseTable";

/// One open INI file: original line buffer, EOF flag and strtok position.
pub struct Reader {
    pub file: String,
    lines: Vec<ini::Line>,
    next: usize,
    pub eof: bool,
    pub line: usize,
    buf: String,
    pos: usize,
}
impl Reader {
    pub fn new(bytes: &[u8], file: &str) -> Result<Self> {
        Ok(Self {
            file: file.into(),
            lines: ini::lines(bytes, file)?,
            next: 0,
            eof: false,
            line: 0,
            buf: String::new(),
            pos: 0,
        })
    }
    /// INI::readLine: EOF is flagged when the final line is consumed.
    pub fn read_line(&mut self) {
        self.pos = 0;
        if self.next >= self.lines.len() {
            self.eof = true;
            self.buf.clear();
            return;
        }
        let line = &self.lines[self.next];
        self.buf.clone_from(&line.text);
        self.line = line.number;
        self.next += 1;
        self.eof = self.next >= self.lines.len();
    }
    /// strtok(NULL, seps) continuing in the current line buffer.
    pub fn token_or_null(&mut self, seps: &str) -> Option<String> {
        let rest = &self.buf[self.pos..];
        let skip = rest.len() - rest.trim_start_matches(|c| seps.contains(c)).len();
        let start = self.pos + skip;
        if start >= self.buf.len() {
            self.pos = self.buf.len();
            return None;
        }
        let end = self.buf[start..]
            .find(|c| seps.contains(c))
            .map_or(self.buf.len(), |i| start + i);
        let token = self.buf[start..end].to_owned();
        self.pos = if end < self.buf.len() {
            end + self.buf[end..].chars().next().unwrap().len_utf8()
        } else {
            end
        };
        Some(token)
    }
    pub fn token(&mut self, seps: &str) -> Result<String> {
        self.token_or_null(seps)
            .ok_or_else(|| self.error("missing token"))
    }
    pub fn next_token(&mut self) -> Result<String> {
        self.token(DEFAULT_SEPARATORS)
    }
    pub fn rest(&mut self) -> Vec<String> {
        std::iter::from_fn(|| self.token_or_null(DEFAULT_SEPARATORS)).collect()
    }
    pub fn error(&self, message: impl std::fmt::Display) -> Error {
        Error(format!("{}:{}: {message}", self.file, self.line))
    }
    /// INI::getNextSubToken: `X:400` style named components.
    fn sub_token(&mut self, expected: &str) -> Result<String> {
        let name = self.token(COLON_SEPARATORS)?;
        if !name.eq_ignore_ascii_case(expected) {
            return Err(self.error(format!("expected {expected}: {name}")));
        }
        self.token(COLON_SEPARATORS)
    }
    /// INI::getNextAsciiString (including its leave-it-broken quote handling).
    fn ascii_string(&mut self) -> String {
        let Some(token) = self.token_or_null(DEFAULT_SEPARATORS) else {
            return String::new();
        };
        if !token.starts_with('"') {
            return token;
        }
        let mut buff = if token.len() > 1 {
            token[1..].to_owned()
        } else {
            String::new()
        };
        match self.token_or_null(QUOTE_SEPARATORS) {
            Some(next) => {
                if next.len() > 1 && next.as_bytes()[1] != b'\t' {
                    buff.push(' ');
                }
                buff.push_str(&next);
            }
            None => {
                if buff.ends_with('"') {
                    buff.pop();
                }
            }
        }
        buff
    }
    /// INI::getNextQuotedAsciiString.
    fn quoted_ascii_string(&mut self) -> Result<String> {
        let Some(token) = self.token_or_null(DEFAULT_SEPARATORS) else {
            return Ok(String::new());
        };
        if !token.starts_with('"') {
            return Ok(token);
        }
        let mut buff = String::new();
        let mut done = false;
        if token.len() > 1 {
            buff = token[1..].to_owned();
            if buff.ends_with('"') {
                buff.pop();
                done = true;
            }
        }
        if !done {
            let next = self.token(QUOTE_SEPARATORS)?;
            if next.len() > 1 && next.as_bytes()[1] != b'\t' {
                buff.push(' ');
                buff.push_str(&next);
            } else if buff.ends_with('"') {
                buff.pop();
            }
        }
        Ok(buff)
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Entry {
    pub token: String,
    pub line: usize,
    pub value: Value,
}
#[derive(Clone, Debug, Serialize)]
pub struct Module {
    pub kind: ModuleKind,
    pub name: String,
    pub tag: String,
    pub fields: Vec<Entry>,
}
/// Parsed field values. Typed variants are literal ports of INI.cpp parsers;
/// `Tokens` keeps the remaining line for parsers not yet ported to a value.
#[derive(Clone, Debug, Serialize)]
pub enum Value {
    Int(i32),
    UInt(u32),
    Real(f32),
    Bool(bool),
    Str(String),
    Strings(Vec<String>),
    Index(i32),
    /// Validated bit-name tokens, applied relative to the previous mask (+/-).
    Flags(Vec<String>),
    Reals(Vec<f32>),
    Ints(Vec<i32>),
    /// A name with a number, e.g. ArmorTemplate::parseArmorCoefficients.
    Keyed(String, f32),
    /// An index-list slot with a named reference, e.g. WeaponTemplateSet::parseWeapon.
    Slot(i32, String),
    Tokens(Vec<String>),
    Block {
        args: Vec<String>,
        fields: Vec<Entry>,
    },
    Module(Module),
}
impl Value {
    pub fn real(&self) -> Option<f32> {
        match self {
            Value::Real(v) => Some(*v),
            _ => None,
        }
    }
    pub fn str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s),
            _ => None,
        }
    }
}

/// Per-load statistics shared across nested parses.
#[derive(Default, Debug, Serialize)]
pub struct Stats {
    pub fields: usize,
    pub typed: usize,
    pub raw_line_parsers: std::collections::BTreeMap<String, usize>,
}

pub fn tables(ids: &[&str]) -> Vec<&'static Table> {
    ids.iter().map(|id| table::table(id)).collect()
}

/// INI::initFromINIMulti: read fields until END; unknown fields are errors.
pub fn init_from_ini(
    r: &mut Reader,
    list: &[&'static Table],
    stats: &mut Stats,
) -> Result<Vec<Entry>> {
    let mut entries = Vec::new();
    loop {
        r.read_line();
        if let Some(field) = r.token_or_null(DEFAULT_SEPARATORS) {
            if field.eq_ignore_ascii_case("END") {
                return Ok(entries);
            }
            let found = list.iter().find_map(|t| {
                t.fields
                    .iter()
                    .take_while(|f| f.token.is_some())
                    .find(|f| f.token == Some(field.as_str()))
                    .or_else(|| {
                        // findFieldParse: the first null-token entry is a catch-all if it has a parser.
                        t.fields.iter().find(|f| f.token.is_none())
                    })
            });
            let Some(spec) = found else {
                return Err(r.error(format!("unknown field '{field}'")));
            };
            let line = r.line;
            let value = parse_field(r, spec, &field, stats).map_err(|e| {
                if e.0.starts_with(&r.file) {
                    e
                } else {
                    r.error(format!("field '{field}': {}", e.0))
                }
            })?;
            stats.fields += 1;
            entries.push(Entry {
                token: field,
                line,
                value,
            });
        }
        if r.eof {
            return Err(r.error("missing END token"));
        }
    }
}

fn names_for(r: &Reader, user: &str) -> Result<&'static [&'static str]> {
    table::names(user).ok_or_else(|| r.error(format!("name list {user} not generated")))
}
fn scan_index(r: &Reader, token: &str, names: &[&str]) -> Result<i32> {
    names
        .iter()
        .position(|n| n.eq_ignore_ascii_case(token))
        .map(|i| i as i32)
        .ok_or_else(|| r.error(format!("'{token}' is not a valid member of the index list")))
}
/// INI::parseBitString32 / BitFlags::parse token validation and +/- mixing rules.
fn flags(r: &mut Reader, names: &[&str]) -> Result<Vec<String>> {
    let mut normal = false;
    let mut relative = false;
    let mut out = Vec::new();
    while let Some(token) = r.token_or_null(DEFAULT_SEPARATORS) {
        if token.eq_ignore_ascii_case("NONE") {
            if normal || relative {
                return Err(r.error("you may not mix normal and +- ops in bitstring lists"));
            }
            out.push("NONE".to_owned());
            break;
        }
        let (sign, name) = match token.as_bytes()[0] {
            b'+' | b'-' => (true, &token[1..]),
            _ => (false, token.as_str()),
        };
        if sign && normal || !sign && relative {
            return Err(r.error("you may not mix normal and +- ops in bitstring lists"));
        }
        // The names match without case (stricmp); keep the listed spelling.
        let index = scan_index(r, name, names)?;
        normal |= !sign;
        relative |= sign;
        out.push(format!(
            "{}{}",
            &token[..usize::from(sign)],
            names[index as usize]
        ));
    }
    Ok(out)
}
const RADS_PER_DEGREE: f32 = std::f32::consts::PI / 180.0;
const SECONDS_PER_LOGICFRAME: f32 = 1.0 / 30.0;

fn parse_field(
    r: &mut Reader,
    spec: &table::Field,
    field: &str,
    stats: &mut Stats,
) -> Result<Value> {
    // W3DModelDrawModuleData::parseConditionState returns before initFromINI for
    // PARSE_ALIAS: the alias adds flags to the previous state on this line only.
    if spec.parser == "W3DModelDrawModuleData::parseConditionState"
        && spec.user.contains("PARSE_ALIAS")
    {
        let names = table::bit_names("ModelConditionFlags::parseFromINI").unwrap_or_default();
        stats.typed += 1;
        return Ok(Value::Flags(flags(r, names)?));
    }
    if let Some(subs) = table::block_parser(spec.parser) {
        return parse_block(r, spec, field, subs, stats);
    }
    let real = |r: &mut Reader| -> Result<f32> { ini::scan_real(&r.next_token()?) };
    let ported = match spec.parser {
        "ArmorTemplate::parseArmorCoefficients" => {
            let damage = r.next_token()?;
            let pct = ini::scan_percent(&r.next_token()?)?;
            if !damage.eq_ignore_ascii_case("Default") {
                let names = table::bit_names("DamageTypeFlags::parseFromINI").unwrap_or_default();
                scan_index(r, &damage, names)?;
            }
            Some(Value::Keyed(damage, pct))
        }
        "WeaponTemplateSet::parseWeapon" => {
            let token = r.next_token()?;
            let slot = scan_index(r, &token, names_for(r, "TheWeaponSlotTypeNames")?)?;
            Some(Value::Slot(slot, r.next_token()?))
        }
        "WeaponTemplate::parseShotDelay" => {
            // Single "ms" or "Min:a Max:b"; a missing Max repeats Min.
            let frames = |ms: i32| (ms as f32 * (30.0_f32 / 1000.0)).ceil() as i32;
            let token = r
                .token_or_null(COLON_SEPARATORS)
                .ok_or_else(|| r.error("missing delay"))?;
            let (min, max) = if token.eq_ignore_ascii_case("Min") {
                let min = ini::scan_int(&r.token(COLON_SEPARATORS)?)?;
                match r.token_or_null(COLON_SEPARATORS) {
                    Some(t) if t.eq_ignore_ascii_case("Max") => {
                        (min, ini::scan_int(&r.token(COLON_SEPARATORS)?)?)
                    }
                    _ => (min, min),
                }
            } else {
                let v = ini::scan_int(&token)?;
                (v, v)
            };
            Some(Value::Ints(vec![frames(min), frames(max)]))
        }
        "GeometryInfo::parseGeometryType" => {
            let token = r.next_token()?;
            Some(Value::Index(scan_index(
                r,
                &token,
                names_for(r, "GeometryNames")?,
            )?))
        }
        // TurretAIData::parseTurretSweep/parseTurretSweepSpeed: a weapon slot, then
        // an angle in degrees or a speed factor for that slot.
        "TurretAIData::parseTurretSweep" | "TurretAIData::parseTurretSweepSpeed" => {
            let token = r.next_token()?;
            let slot = scan_index(r, &token, names_for(r, "TheWeaponSlotTypeNames")?)?;
            let v = real(r)?;
            let v = if spec.parser == "TurretAIData::parseTurretSweep" {
                v * RADS_PER_DEGREE
            } else {
                v
            };
            Some(Value::Keyed(slot.to_string(), v))
        }
        // INI::parseCoord2D appended to m_scatterTargets.
        "WeaponTemplate::parseScatterTarget" => Some(Value::Reals(vec![
            ini::scan_real(&r.sub_token("X")?)?,
            ini::scan_real(&r.sub_token("Y")?)?,
        ])),
        "GeometryInfo::parseGeometryIsSmall" => {
            Some(Value::Bool(ini::scan_bool(&r.next_token()?)?))
        }
        "GeometryInfo::parseGeometryHeight"
        | "GeometryInfo::parseGeometryMajorRadius"
        | "GeometryInfo::parseGeometryMinorRadius" => Some(Value::Real(real(r)?)),
        _ => None,
    };
    if let Some(value) = ported {
        stats.typed += 1;
        return Ok(value);
    }
    let short = spec.parser.strip_prefix("INI::").unwrap_or("");
    let value = match short {
        "parseInt" => Value::Int(ini::scan_int(&r.next_token()?)?),
        "parseUnsignedInt" => Value::UInt(ini::scan_unsigned_int(&r.next_token()?)?),
        "parseUnsignedByte" | "parseShort" | "parseUnsignedShort" => {
            let v = ini::scan_int(&r.next_token()?)?;
            let (lo, hi) = match short {
                "parseUnsignedByte" => (0, 255),
                "parseShort" => (-32768, 32767),
                _ => (0, 65535),
            };
            if v < lo || v > hi {
                return Err(r.error(format!("value {v} out of range")));
            }
            Value::Int(v)
        }
        "parseReal" => Value::Real(real(r)?),
        "parsePositiveNonZeroReal" => {
            let v = real(r)?;
            if v <= 0.0 {
                return Err(r.error(format!("invalid Real value {v} -- expected > 0")));
            }
            Value::Real(v)
        }
        "parseAngleReal" => Value::Real(real(r)? * RADS_PER_DEGREE),
        "parseAngularVelocityReal" => {
            Value::Real(real(r)? * (SECONDS_PER_LOGICFRAME * RADS_PER_DEGREE))
        }
        "parseVelocityReal" => Value::Real(real(r)? * SECONDS_PER_LOGICFRAME),
        "parseAccelerationReal" => {
            Value::Real(real(r)? * (SECONDS_PER_LOGICFRAME * SECONDS_PER_LOGICFRAME))
        }
        "parseDurationReal" => Value::Real(real(r)? * (30.0_f32 / 1000.0)),
        "parseDurationUnsignedInt" | "parseDurationUnsignedShort" => {
            let frames = rgenerals_compat::numeric::milliseconds_to_frames(ini::scan_unsigned_int(
                &r.next_token()?,
            )?);
            Value::UInt(if short == "parseDurationUnsignedShort" {
                frames as u16 as u32
            } else {
                frames
            })
        }
        "parsePercentToReal" => Value::Real(ini::scan_percent(&r.token(PERCENT_SEPARATORS)?)?),
        "parseBool" | "parseBitInInt32" => Value::Bool(ini::scan_bool(&r.next_token()?)?),
        "parseAsciiString" => Value::Str(r.ascii_string()),
        "parseQuotedAsciiString" => Value::Str(r.quoted_ascii_string()?),
        "parseAsciiStringVector" | "parseAsciiStringVectorAppend" => Value::Strings(r.rest()),
        "parseIndexList" | "parseByteSizedIndexList" => {
            let names = names_for(r, spec.user)?;
            let token = r.next_token()?;
            Value::Index(scan_index(r, &token, names)?)
        }
        "parseBitString8" | "parseBitString32" => {
            let names = names_for(r, spec.user)?;
            Value::Flags(flags(r, names)?)
        }
        "parseCoord3D" => Value::Reals(vec![
            ini::scan_real(&r.sub_token("X")?)?,
            ini::scan_real(&r.sub_token("Y")?)?,
            ini::scan_real(&r.sub_token("Z")?)?,
        ]),
        "parseCoord2D" => Value::Reals(vec![
            ini::scan_real(&r.sub_token("X")?)?,
            ini::scan_real(&r.sub_token("Y")?)?,
        ]),
        "parseICoord2D" => Value::Ints(vec![
            ini::scan_int(&r.sub_token("X")?)?,
            ini::scan_int(&r.sub_token("Y")?)?,
        ]),
        "parseRGBColor" => {
            let mut c = vec![];
            for name in ["R", "G", "B"] {
                let t = r.sub_token(name)?;
                c.push(color_component(r, &t)?);
            }
            Value::Ints(c)
        }
        "parseRGBAColorInt" | "parseColorInt" => {
            let mut c = vec![];
            for (i, name) in ["R", "G", "B", "A"].into_iter().enumerate() {
                match r.token_or_null(COLON_SEPARATORS) {
                    None if i == 3 => c.push(255),
                    None => return Err(r.error("incomplete color")),
                    Some(t) if !t.eq_ignore_ascii_case(name) => {
                        return Err(r.error(format!("expected {name}: {t}")));
                    }
                    Some(_) => {
                        let t = r.token(COLON_SEPARATORS)?;
                        c.push(color_component(r, &t)?);
                    }
                }
            }
            Value::Ints(c)
        }
        // Single-token named references; resolution happens after loading.
        "parseAndTranslateLabel"
        | "parseMappedImage"
        | "parseAudioEventRTS"
        | "parseDynamicAudioEventRTS"
        | "parseThingTemplate"
        | "parseArmorTemplate"
        | "parseWeaponTemplate"
        | "parseFXList"
        | "parseParticleSystemTemplate"
        | "parseDamageFX"
        | "parseObjectCreationList"
        | "parseUpgradeTemplate"
        | "parseSpecialPowerTemplate"
        | "parseScience"
        | "parseAnim2DTemplate" => Value::Str(r.next_token()?),
        _ => match table::bit_names(spec.parser) {
            Some(names) if spec.parser.ends_with("::parseFromINI") => {
                Value::Flags(flags(r, names)?)
            }
            Some(names) if spec.parser.ends_with("::parseSingleBitFromINI") => {
                let token = r.next_token()?;
                Value::Index(scan_index(r, &token, names)?)
            }
            _ => {
                *stats
                    .raw_line_parsers
                    .entry(spec.parser.to_owned())
                    .or_default() += 1;
                return Ok(Value::Tokens(r.rest()));
            }
        },
    };
    let _ = field;
    stats.typed += 1;
    Ok(value)
}
fn color_component(r: &Reader, token: &str) -> Result<i32> {
    let v = ini::scan_int(token)?;
    if !(0..=255).contains(&v) {
        return Err(r.error(format!("color component {v} out of range")));
    }
    Ok(v)
}

fn parse_block(
    r: &mut Reader,
    spec: &table::Field,
    field: &str,
    subs: &[(&str, &str)],
    stats: &mut Stats,
) -> Result<Value> {
    if subs.iter().any(|(k, _)| *k == "module") {
        return parse_module(r, spec, stats).map(Value::Module);
    }
    let mut list: Vec<&'static Table> = Vec::new();
    for (kind, id) in subs {
        let add: Vec<&'static Table> = match *kind {
            "table" => vec![table::table(id)],
            "chain" => table::chain(id),
            "object" => vec![table::table(OBJECT_TABLE)],
            _ => {
                return Err(r.error(format!(
                    "block parser {} for '{field}' is not ported",
                    spec.parser
                )));
            }
        };
        for t in add {
            if !list.iter().any(|x| std::ptr::eq(*x, t)) {
                list.push(t);
            }
        }
    }
    if list.is_empty() {
        return Err(r.error(format!(
            "block parser {} for '{field}' has no tables",
            spec.parser
        )));
    }
    let mut args = r.rest();
    // W3DModelDrawModuleData::parseConditionState(PARSE_NORMAL) reads its arguments as
    // ModelConditionFlags, without case ("ConditionState = None"); a bare ConditionState
    // is the blank flag set, as NONE.
    if spec.parser == "W3DModelDrawModuleData::parseConditionState"
        && spec.user.contains("PARSE_NORMAL")
    {
        if args.is_empty() {
            args.push("NONE".to_owned());
        }
        let names = table::bit_names("ModelConditionFlags::parseFromINI").unwrap_or_default();
        for arg in &mut args {
            if arg.eq_ignore_ascii_case("NONE") {
                *arg = "NONE".to_owned();
            } else if let Some(name) = names.iter().find(|n| n.eq_ignore_ascii_case(arg)) {
                *arg = (*name).to_owned();
            }
        }
    }
    let fields = init_from_ini(r, &list, stats)?;
    Ok(Value::Block { args, fields })
}

/// ThingTemplate::parseModuleName + ModuleFactory::newModuleDataFromINI.
fn parse_module(r: &mut Reader, spec: &table::Field, stats: &mut Stats) -> Result<Module> {
    let name = r.next_token()?;
    let tag = r
        .next_token()
        .map_err(|_| r.error(format!("module tag not found for module '{name}'")))?;
    let (kind, body) = match spec.user {
        u if u.contains("MODULETYPE_BEHAVIOR") => (ModuleKind::Behavior, false),
        u if u.contains("999") => (ModuleKind::Behavior, true),
        u if u.contains("MODULETYPE_DRAW") => (ModuleKind::Draw, false),
        u if u.contains("MODULETYPE_CLIENT_UPDATE") => (ModuleKind::ClientUpdate, false),
        u => return Err(r.error(format!("unknown module type {u}"))),
    };
    let entry = table::module(&name, kind)
        .ok_or_else(|| r.error(format!("unknown {kind:?} module '{name}'")))?;
    if body != (entry.interfaces & MODULEINTERFACE_BODY != 0) {
        return Err(r.error(if body {
            "Only Body allowed here"
        } else {
            "No Body allowed here"
        }));
    }
    let fields = init_from_ini(r, &tables(entry.tables), stats)?;
    Ok(Module {
        kind,
        name,
        tag,
        fields,
    })
}
