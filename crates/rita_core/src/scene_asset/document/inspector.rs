//! 原稿欄位以 Reflect 結構探索，寫入仍通過具體 Serde 型別及整份原稿驗證。
use super::*;
use bevy_reflect::{Reflect, TypeInfo, Typed, enums::VariantInfo};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

#[derive(Clone, Copy, Default, Serialize, Deserialize, Reflect, PartialEq, Debug)]
pub enum Lens {
    #[default]
    Orthographic,
    Perspective,
}

#[derive(Clone, Serialize, Deserialize, Reflect)]
#[serde(deny_unknown_fields)]
pub struct CameraSettings {
    pub target: [f32; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
    #[serde(default)]
    pub projection: Lens,
}

impl CameraSettings {
    /// 專案預設與場景鏡頭共用可接受的數值域。
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.target.iter().all(|v| v.abs() <= 100000.)
                && self.yaw.is_finite()
                && (-1.55..=1.55).contains(&self.pitch)
                && (0.25..=4.).contains(&self.zoom),
            "invalid camera"
        );
        Ok(())
    }
}

/// 額外型別無須表單分支。巢狀葉值可以更改，不能用替換父物件繞過唯讀或變更未知版本。
#[test]
fn registered_struct() -> Result<()> {
    #[derive(Serialize, Deserialize, Reflect)]
    #[serde(deny_unknown_fields)]
    struct Stats {
        hp: u32,
        name: String,
    }
    #[derive(Serialize, Deserialize, Reflect)]
    #[serde(deny_unknown_fields)]
    struct Game {
        stats: Stats,
        active: bool,
    }
    let mut r = Registry::builtins()?;
    let rules = &[
        ("stats.hp", Rule::Range(0., 100.)),
        ("stats.name", Rule::ReadOnly),
    ];
    r.register::<Game>("test.game", 2, rules)?;
    assert!(r.register::<Game>("test.game", 2, &[]).is_err());
    assert!(
        r.register::<Game>("test.bad", 2, &[("missing", Rule::ReadOnly)])
            .is_err()
    );
    let target = format!("{:032x}", 1);
    let raw = json!({"version":2,"kind":"scene","materials":"a.material","nodes":[{"id":target,"components":[
        {"type":"rita.transform","version":1,"data":{"translation":[0,0,0],"scale":[1,1,1]}},
        {"type":"rita.mesh_instance","version":1,"data":{"material":target,"mesh":"cube"}},
        {"type":"test.game","version":2,"data":{"stats":{"hp":1,"name":"A"},"active":true}},
        {"type":"test.future","version":7,"data":{"x":10}}
    ]}]});
    let doc = SceneDocument::decode(&serde_json::to_vec(&raw)?, &[])?;
    let (next, b, a) = r.edit_node(&doc, &target, "test.game", "stats.hp", &json!(100))?;
    assert_eq!((b, a), (json!(1), json!(100)));
    assert_eq!(r.diagnostics(&next).len(), 1);
    for (p, v) in [
        ("stats.hp", json!(101)),
        ("stats.hp", json!(1.5)),
        ("stats.name", json!("B")),
        ("stats", json!({"hp":1,"name":"B"})),
        ("active", json!("true")),
    ] {
        assert!(r.edit_node(&next, &target, "test.game", p, &v).is_err());
    }
    assert!(
        r.edit_node(&next, &target, "test.future", "x", &json!(2))
            .is_err()
    );
    let (_, b, _) = r.edit_node(&next, &target, MESH, "layers", &json!(1))?;
    assert_eq!(b, json!(u32::MAX));
    Ok(())
}

#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::scene_asset) struct Overrides {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_color: Option<[f32; 4]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unlit: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub no_outline: Option<bool>,
}
impl Overrides {
    /// 未覆寫的欄位繼續跟隨外部材質庫。
    pub(super) fn validate(&self) -> Result<()> {
        ensure!(
            self.base_color
                .is_none_or(|c| c.iter().all(|v| (0.0..=1.).contains(v))),
            "invalid override color"
        );
        Ok(())
    }
}

#[derive(Reflect, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Surface {
    base_color: [f32; 4],
    unlit: bool,
    no_outline: bool,
}

/// 只擷取作者可改的材質屬性，不複製 GPU 或紋理資源。
fn surface(mat: &rita_render::RenderMaterial) -> Surface {
    Surface {
        base_color: mat.base_color,
        unlit: mat.options.unlit,
        no_outline: mat.options.no_outline,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Rule {
    ReadOnly,
    Range(f64, f64),
    Guid,
    Plain,
}

#[derive(Clone, Debug)]
pub struct Field {
    pub path: String,
    pub rule: Rule,
    pub variants: Vec<&'static str>,
    pub value: Value,
}

#[derive(Debug)]
pub struct Group {
    pub target: String,
    pub component: String,
    pub version: u32,
    pub fields: Vec<Field>,
}

struct Schema {
    info: &'static TypeInfo,
    normalize: fn(Value) -> Result<Value>,
    rules: &'static [(&'static str, Rule)],
}

pub struct Registry {
    schemas: HashMap<(&'static str, u32), Schema>,
}

/// 展開具名 struct，保留固定數值陣列為一欄，僅接受無載荷 enum。
fn walk(
    schema: &Schema,
    info: &'static TypeInfo,
    data: &Value,
    prefix: &str,
    out: &mut Vec<Field>,
) -> Result<()> {
    let TypeInfo::Struct(record) = info else {
        anyhow::bail!("expected struct")
    };
    ensure!(prefix.len() < 256, "nested field path too long");
    for field in record.iter() {
        let path = format!("{prefix}{}", field.name());
        let ty = field.type_info().context("missing field metadata")?;
        let value = data
            .get(field.name())
            .with_context(|| format!("missing {path}"))?;
        if matches!(ty, TypeInfo::Struct(_)) {
            walk(schema, ty, value, &format!("{path}."), out)?;
            continue;
        }
        let rule = schema
            .rules
            .iter()
            .find(|(p, _)| *p == path)
            .map_or(Rule::Plain, |r| r.1);
        let variants = match ty {
            TypeInfo::Enum(e) if !ty.is::<Option<u32>>() => {
                ensure!(
                    e.iter().all(|v| matches!(v, VariantInfo::Unit(_)))
                        && e.variant_names().iter().any(|v| value == v),
                    "unsupported enum {path}"
                );
                e.variant_names().to_vec()
            }
            _ => Vec::new(),
        };
        ensure!(
            value.is_boolean()
                || value.is_number()
                || value.is_string()
                || value
                    .as_array()
                    .is_some_and(|a| (1..=4).contains(&a.len()) && a.iter().all(Value::is_number)),
            "unsupported field {path}"
        );
        out.push(Field {
            path,
            rule,
            variants,
            value: value.clone(),
        });
    }
    Ok(())
}

impl Schema {
    /// 從已正規化的原稿值建立控制項，同時檢查範圍及識別碼。
    fn fields(&self, data: &Value) -> Result<Vec<Field>> {
        let mut fields = Vec::new();
        walk(self, self.info, data, "", &mut fields)?;
        for field in &fields {
            let value = &field.value;
            match field.rule {
                Rule::Range(min, max) => {
                    let valid = |v: &Value| v.as_f64().is_some_and(|x| (min..=max).contains(&x));
                    ensure!(
                        value
                            .as_array()
                            .map_or_else(|| valid(value), |a| a.iter().all(valid)),
                        "{} outside {min}..={max}",
                        field.path
                    );
                }
                Rule::Guid => {
                    identifier(value.as_str().context("expected GUID")?)?;
                }
                _ => {}
            }
        }
        Ok(fields)
    }

    /// 只允許修改反射出的葉欄位，回讀具體型別以取得實際精度及收據。
    fn replace(&self, data: &mut Value, path: &str, value: &Value) -> Result<(Value, Value)> {
        let field = self
            .fields(data)?
            .into_iter()
            .find(|f| f.path == path)
            .context("unknown field")?;
        ensure!(field.rule != Rule::ReadOnly, "read-only field {path}");
        let pointer = format!("/{}", path.replace('.', "/"));
        let next = if field.rule == Rule::Guid {
            json!(format!(
                "{:032x}",
                identifier(value.as_str().context("expected GUID")?)?
            ))
        } else {
            value.clone()
        };
        ensure!(
            next.is_string() == field.value.is_string() && !next.is_null(),
            "wrong field type"
        );
        *data.pointer_mut(&pointer).context("missing field")? = next;
        *data = (self.normalize)(data.take())?;
        self.fields(data)?;
        let after = data.pointer(&pointer).context("missing result")?.clone();
        ensure!(after != field.value, "unchanged field");
        Ok((field.value, after))
    }
}

impl Registry {
    /// 建立原稿專用的型別表，避免將執行期 Transform 的四元數當成作者角度。
    pub fn builtins() -> Result<Self> {
        use Rule::*;
        let mut r = Self {
            schemas: HashMap::new(),
        };
        r.register::<Pose>(TRANSFORM, 1, &[("scale", Range(1e-46, f32::MAX as f64))])?;
        r.register::<Mesh>(
            MESH,
            1,
            &[
                ("mesh", ReadOnly),
                ("material", Guid),
                ("layers", Range(1., u32::MAX as f64)),
            ],
        )?;
        r.register::<EntityLink>(LINK, 1, &[("target", Guid)])?;
        r.register::<CameraSettings>(
            "rita.camera",
            1,
            &[
                ("target", Range(-100000., 100000.)),
                ("pitch", Range(-1.55, 1.55)),
                ("zoom", Range(0.25, 4.)),
            ],
        )?;
        r.register::<Surface>("rita.material", 1, &[("base_color", Range(0., 1.))])?;
        Ok(r)
    }

    /// 登錄與原稿同名的具體型別及欄位限制，拒絕重複鍵和不明路徑。
    pub fn register<T: Typed + Serialize + DeserializeOwned>(
        &mut self,
        key: &'static str,
        version: u32,
        rules: &'static [(&'static str, Rule)],
    ) -> Result<()> {
        ensure!(
            crate::identity::valid_type_key(key)
                && version > 0
                && key != "rita.hierarchy"
                && !self.schemas.contains_key(&(key, version)),
            "invalid or duplicate registration {key}"
        );
        let mut seen = HashSet::new();
        for (path, rule) in rules {
            let mut ty = T::type_info();
            for name in path.split('.') {
                let TypeInfo::Struct(s) = ty else {
                    anyhow::bail!("invalid path {path}")
                };
                ty = s
                    .field(name)
                    .and_then(|f| f.type_info())
                    .context("unknown rule path")?;
            }
            ensure!(
                !matches!(ty, TypeInfo::Struct(_)) && seen.insert(path),
                "invalid rule {path}"
            );
            if let Rule::Range(a, b) = rule {
                ensure!(a <= b, "invalid range");
            }
        }
        ensure!(
            matches!(T::type_info(), TypeInfo::Struct(_)),
            "expected struct"
        );
        self.schemas.insert(
            (key, version),
            Schema {
                info: T::type_info(),
                rules,
                normalize: |v| Ok(serde_json::to_value(serde_json::from_value::<T>(v)?)?),
            },
        );
        Ok(())
    }

    /// 套用作者預設值，並將 GUID 正規化為小寫。
    fn data<'a>(
        &'a self,
        key: &'a str,
        version: u32,
        raw: &RawValue,
    ) -> Result<(&'a Schema, Value)> {
        ensure!(
            !matches!(key, "rita.camera" | "rita.material"),
            "reserved component"
        );
        let schema = self
            .schemas
            .get(&(key, version))
            .context("unregistered component")?;
        let c: Component<Value> = serde_json::from_str(raw.get())?;
        let mut data = (schema.normalize)(c.data)?;
        if key == MESH && data["layers"].is_null() {
            data["layers"] = json!(u32::MAX);
        }
        for (p, rule) in schema.rules {
            if *rule == Rule::Guid {
                let slot = data
                    .pointer_mut(&format!("/{}", p.replace('.', "/")))
                    .context("missing GUID")?;
                *slot = json!(format!(
                    "{:032x}",
                    identifier(slot.as_str().context("expected GUID")?)?
                ));
            }
        }
        Ok((schema, data))
    }

    /// 編輯器依自己的型別表區分已註冊作者資料與仍須以原文保存的元件。
    pub fn diagnostics(&self, doc: &SceneDocument) -> Vec<String> {
        let mut messages = Vec::new();
        for n in &doc.file.nodes {
            for raw in &n.components {
                let Ok(h) = serde_json::from_str::<Header>(raw.get()) else {
                    continue;
                };
                if matches!(h.key.as_str(), TRANSFORM | MESH | LINK) && h.version == 1 {
                    continue;
                }
                if let Err(error) = self
                    .data(&h.key, h.version, raw)
                    .and_then(|(s, d)| s.fields(&d))
                {
                    messages.push(format!(
                        "{}: preserved {} v{} (read only: {error})",
                        n.id, h.key, h.version
                    ));
                }
            }
        }
        messages
    }

    /// 依原稿順序產生節點欄位，未知或無法匹配的版本只列標頭。
    pub fn inspect(
        &self,
        doc: &SceneDocument,
        id: u128,
        mat: &rita_render::RenderMaterial,
        defaults: &CameraSettings,
    ) -> Result<Vec<Group>> {
        let node = doc
            .file
            .nodes
            .iter()
            .find(|n| identifier(&n.id).ok() == Some(id))
            .context("unknown target")?;
        let mut groups = Vec::new();
        for raw in &node.components {
            let h: Header = serde_json::from_str(raw.get())?;
            let fields = self
                .data(&h.key, h.version, raw)
                .and_then(|(s, d)| s.fields(&d))
                .unwrap_or_default();
            groups.push(Group {
                target: format!("{id:032x}"),
                component: h.key,
                version: h.version,
                fields,
            });
        }
        for (key, target, data) in [
            (
                "rita.material",
                format!("{:032x}", mat.key.id),
                serde_json::to_value(surface(mat))?,
            ),
            (
                "rita.camera",
                "scene".to_owned(),
                serde_json::to_value(doc.camera(defaults))?,
            ),
        ] {
            groups.push(Group {
                target,
                component: key.into(),
                version: 1,
                fields: self.schemas[&(key, 1)].fields(&data)?,
            });
        }
        Ok(groups)
    }

    /// 將差異套在同 ID 同版本的可寫葉欄位，來源值已相等時仍保留差異。
    pub(super) fn apply_override(
        &self,
        records: &mut [Record],
        local: &str,
        patch: &prefab::Patch,
    ) -> Result<()> {
        let record = records
            .iter_mut()
            .find(|n| n.id == local)
            .context("removed source node")?;
        for raw in &mut record.components {
            let h: Header = serde_json::from_str(raw.get())?;
            if h.key != patch.component {
                continue;
            }
            ensure!(h.version == patch.version, "component version changed");
            let (schema, mut data) = self.data(&h.key, h.version, raw)?;
            let field = schema
                .fields(&data)?
                .into_iter()
                .find(|f| f.path == patch.field)
                .context("removed field")?;
            ensure!(field.rule != Rule::ReadOnly, "read-only override");
            if field.value != patch.value {
                schema.replace(&mut data, &patch.field, &patch.value)?;
            }
            *raw = to_raw_value(&Component {
                key: h.key,
                version: h.version,
                data,
            })?;
            return Ok(());
        }
        anyhow::bail!("removed component")
    }

    /// 只重編相符的已註冊元件，保留其他元件原文，重新驗證父子及強引用。
    pub fn edit_node(
        &self,
        doc: &SceneDocument,
        target: &str,
        key: &str,
        path: &str,
        value: &Value,
    ) -> Result<(SceneDocument, Value, Value)> {
        ensure!(
            !matches!(key, "rita.camera" | "rita.material"),
            "reserved component"
        );
        let id = identifier(target)?;
        let mut file = doc.file.clone();
        let node = file
            .nodes
            .iter_mut()
            .find(|n| identifier(&n.id).ok() == Some(id))
            .context("unknown target")?;
        for raw in &mut node.components {
            let h: Header = serde_json::from_str(raw.get())?;
            if h.key != key {
                continue;
            }
            let (schema, mut data) = self.data(key, h.version, raw)?;
            let (before, after) = schema.replace(&mut data, path, value)?;
            for instance in &mut file.prefabs {
                instance.record(target, key, h.version, path, &after);
            }
            *raw = to_raw_value(&Component {
                key: key.into(),
                version: h.version,
                data,
            })?;
            return Ok((
                SceneDocument::validate(file, doc.source_version, &[])?,
                before,
                after,
            ));
        }
        anyhow::bail!("missing component {key}")
    }

    /// 鏡頭以專案為預設，材質以實際投影為預設，只持久化指定材質欄位。
    pub fn edit_view(
        &self,
        doc: &SceneDocument,
        defaults: &CameraSettings,
        material: Option<&rita_render::RenderMaterial>,
        path: &str,
        value: &Value,
    ) -> Result<(SceneDocument, Value, Value)> {
        let mut file = doc.file.clone();
        let (before, after) = if let Some(mat) = material {
            let mut data = serde_json::to_value(surface(mat))?;
            let diff = self.schemas[&("rita.material", 1)].replace(&mut data, path, value)?;
            let patch = file
                .material_overrides
                .entry(format!("{:032x}", mat.key.id))
                .or_default();
            let mut fields = serde_json::to_value(&*patch)?;
            fields[path] = diff.1.clone();
            *patch = serde_json::from_value(fields)?;
            diff
        } else {
            let mut data = serde_json::to_value(doc.camera(defaults))?;
            let diff = self.schemas[&("rita.camera", 1)].replace(&mut data, path, value)?;
            file.camera = Some(serde_json::from_value(data)?);
            diff
        };
        Ok((
            SceneDocument::validate(file, doc.source_version, &[])?,
            before,
            after,
        ))
    }
}

impl SceneDocument {
    /// 使用已保存的場景鏡頭，未曾編輯時沿用專案設定。
    pub fn camera<'a>(&'a self, defaults: &'a CameraSettings) -> &'a CameraSettings {
        self.file.camera.as_ref().unwrap_or(defaults)
    }
}
