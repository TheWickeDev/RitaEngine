//! 反射表單與暫存輸入。任何 widget 只交出候選值，提交仍走 Project 交易。
use super::{EditorCommand, Selection, Shell, Transaction};
use anyhow::{Result, ensure};
use gpui::{Context, Div, KeyDownEvent, div, prelude::*, px, rgb};
use rita_core::scene_asset::document::inspector::{Field, Group, Rule};
use serde_json::{Value, json};

const ACCENT: u32 = 0x66e4c2;
const SUB: u32 = 0x989fb3;

pub(super) struct Draft {
    tx: Transaction,
    generation: u64,
    selection: Selection,
    axis: Option<usize>,
    text: String,
    fresh: bool,
}

/// 自訂色票替換線性 RGB，保留原始透明度。回傳顯示色與新的完整值。
fn palette(value: &Value) -> Vec<(u32, Value)> {
    [
        0xf27865u32,
        0xffce70,
        0x66e4c2,
        0x729dff,
        0xc78ffa,
        0xffffff,
    ]
    .into_iter()
    .map(|color| {
        let mut v = value.clone();
        for (i, shift) in [16, 8, 0].into_iter().enumerate() {
            v[i] = json!((((color >> shift) & 255) as f32 / 255.).powf(2.2));
        }
        (color, v)
    })
    .collect()
}

type Widget = fn(&Shell, &Transaction, &mut Context<Shell>) -> Div;
const WIDGETS: &[(&str, &str, Widget)] = &[("rita.material", "base_color", Shell::swatches)];

/// 將草稿寫進單一純量或陣列元素，拒絕把 JSON 物件當數值。
fn input_value(value: &Value, axis: Option<usize>, text: &str) -> Result<Value> {
    let mut out = value.clone();
    let slot = match axis {
        Some(i) => out
            .get_mut(i)
            .ok_or_else(|| anyhow::anyhow!("invalid axis"))?,
        None => &mut out,
    };
    if slot.is_string() {
        *slot = json!(text);
    } else {
        let number: Value = serde_json::from_str(text)?;
        ensure!(number.is_number(), "expected number");
        *slot = number;
    }
    Ok(out)
}

impl Shell {
    /// 雙後端視窗測試沿用表單的列舉及布林按鍵，檢查下一版投影和反射讀值。
    pub(super) fn exercise_field(&mut self, cx: &mut Context<Self>) -> Result<()> {
        let Selection::Node(id) = self.selected else {
            anyhow::bail!("missing selection")
        };
        let (key, path) = if self.step == 13 {
            ("rita.camera", "projection")
        } else {
            ("rita.material", "unlit")
        };
        let field = |groups: Vec<Group>| -> Result<(Group, Field)> {
            let group = groups
                .into_iter()
                .find(|g| g.component == key && !g.fields.is_empty())
                .ok_or_else(|| anyhow::anyhow!("missing group"))?;
            let f = group
                .fields
                .iter()
                .find(|f| f.path == path)
                .ok_or_else(|| anyhow::anyhow!("missing field"))?
                .clone();
            Ok((group, f))
        };
        let (g, f) = field(self.project.inspect(id)?)?;
        self.activate(
            self.generation,
            self.selected,
            self.field_tx(&g, &f),
            None,
            &f.variants,
            cx,
        );
        ensure!(field(self.project.inspect(id)?)?.1.value != f.value);
        Ok(())
    }

    /// 由繪製時的選取及快照固定欄位地址，供按鍵、草稿及色票共用。
    fn field_tx(&self, g: &Group, f: &Field) -> Transaction {
        let snapshot = self.project.snapshot();
        Transaction {
            transaction_id: format!("field-{}-{}", self.generation, snapshot.revision),
            source: snapshot.source.into(),
            expected_revision: snapshot.revision,
            commands: vec![EditorCommand {
                target: g.target.clone(),
                component: g.component.clone(),
                field: f.path.clone(),
                value: f.value.clone(),
            }],
        }
    }

    /// 點選可寫欄位。布林及列舉立即切換，其他純量點選後輸入取代。
    fn activate(
        &mut self,
        generation: u64,
        selection: Selection,
        mut tx: Transaction,
        axis: Option<usize>,
        variants: &[&str],
        cx: &mut Context<Self>,
    ) {
        if self.busy
            || generation != self.generation
            || selection != self.selected
            || tx.expected_revision != self.project.snapshot().revision
        {
            return;
        }
        self.draft = None;
        let value = &mut tx.commands[0].value;
        if let Some(v) = value.as_bool() {
            *value = json!(!v);
        } else if let Some(i) = variants.iter().position(|v| value == v) {
            *value = json!(variants[(i + 1) % variants.len()]);
        } else {
            let slot = axis.map_or(&*value, |i| &value[i]);
            let text = slot
                .as_str()
                .map_or_else(|| slot.to_string(), str::to_owned);
            self.draft = Some(Draft {
                generation,
                selection,
                tx,
                axis,
                text,
                fresh: true,
            });
            cx.notify();
            return;
        }
        self.submit(generation, &tx, cx);
    }

    /// 草稿優先消費鍵盤事件。Enter 嘗試提交、Escape 放棄，錯誤保留可修正的文字。
    pub(super) fn draft_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let Some(mut d) = self.draft.take() else {
            return;
        };
        cx.notify();
        if self.selected != d.selection
            || self.generation != d.generation
            || d.tx.expected_revision != self.project.snapshot().revision
        {
            return;
        }
        let key = &event.keystroke;
        match key.key.as_str() {
            "escape" => return,
            "enter" => {
                match input_value(&d.tx.commands[0].value, d.axis, &d.text) {
                    Ok(v) => {
                        let mut tx = d.tx.clone();
                        tx.commands[0].value = v;
                        self.submit(d.generation, &tx, cx);
                        if self.project.snapshot().revision != d.tx.expected_revision {
                            return;
                        }
                    }
                    Err(e) => self.message(true, format!("Invalid input · {e}")),
                }
                d.fresh = true;
            }
            "backspace" | "delete" => {
                if d.fresh || key.key == "delete" {
                    d.text.clear();
                } else {
                    d.text.pop();
                }
                d.fresh = false;
            }
            "a" if key.modifiers.control => d.fresh = true,
            _ => {
                let chars = if key.modifiers.control && key.key == "v" {
                    cx.read_from_clipboard().and_then(|item| item.text())
                } else if !key.modifiers.control && !key.modifiers.alt {
                    key.key_char
                        .clone()
                        .or_else(|| (key.key.len() == 1).then(|| key.key.clone()))
                } else {
                    None
                };
                if let Some(chars) =
                    chars.filter(|s| !s.chars().any(char::is_control) && s.len() <= 256)
                {
                    if d.fresh {
                        d.text.clear();
                    }
                    if d.text.len() + chars.len() <= 256 {
                        d.text.push_str(&chars);
                    }
                    d.fresh = false;
                }
            }
        }
        self.draft = Some(d);
    }

    /// 依註冊的自訂 widget 產生色票，回呼仍檢查專案世代與原選取。
    fn swatches(&self, tx: &Transaction, cx: &mut Context<Self>) -> Div {
        let generation = self.generation;
        let selection = self.selected;
        div()
            .flex()
            .gap_1()
            .my_1()
            .children(
                palette(&tx.commands[0].value)
                    .into_iter()
                    .map(|(color, v)| {
                        let mut edit = tx.clone();
                        edit.commands[0].value = v;
                        div()
                            .id(("swatch", color as usize))
                            .flex_1()
                            .rounded_sm()
                            .h(px(20.))
                            .bg(rgb(color))
                            .cursor_pointer()
                            .border_1()
                            .border_color(rgb(0x22252e))
                            .hover(|s| s.border_color(rgb(0xffffff)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if this.selected == selection {
                                    this.draft = None;
                                    this.submit(generation, &edit, cx);
                                }
                            }))
                    }),
            )
    }

    /// 由反射欄位建立數值格、唯讀值和選項，按欄位路徑掛接自訂控制項。
    fn field_row(&self, g: &Group, f: &Field, cx: &mut Context<Self>) -> Div {
        let tx = self.field_tx(g, f);
        let generation = self.generation;
        let selection = self.selected;
        let mut row = div().my_1();
        let title = match f.path.as_str() {
            "translation" => "Position",
            "rotation_degrees" => "Rotation °",
            "scale" => "Scale",
            "base_color" => "Linear RGBA",
            "no_outline" => "No outline",
            "yaw" => "Yaw rad",
            "pitch" => "Pitch rad",
            name => name,
        };
        let read = f.rule == Rule::ReadOnly;
        let wide = f.rule == Rule::Guid || f.path == "base_color" || title.len() > 12;
        let mut cells = div().flex().flex_1().min_w_0().gap_1();
        let count = f.value.as_array().map_or(1, Vec::len);
        for i in 0..count {
            let axis = f.value.is_array().then_some(i);
            let v = axis.map_or(&f.value, |idx| &f.value[idx]);
            let active = self.draft.as_ref().filter(|d| {
                let cmd = &d.tx.commands[0];
                d.axis == axis
                    && cmd.field == f.path
                    && cmd.component == g.component
                    && cmd.target == g.target
            });
            let mut label = if let Some(d) = active {
                format!("{}│", d.text)
            } else if let Some(v) = v.as_str() {
                v.to_owned()
            } else if let Some(b) = v.as_bool() {
                if b { "On".into() } else { "Off".into() }
            } else if v.is_f64() {
                format!("{:.3}", v.as_f64().unwrap())
            } else {
                v.to_string()
            };
            if !f.variants.is_empty() {
                label.push_str("  ▾");
            }
            let mut cell = div()
                .flex_1()
                .min_w_0()
                .rounded_sm()
                .py_1()
                .px_1()
                .truncate()
                .text_size(px(if f.rule == Rule::Guid { 11. } else { 12. }))
                .bg(rgb(if active.is_some() { 0x254440 } else { 0x13161d }))
                .text_color(rgb(if read { SUB } else { 0xe1e6f4 }));
            if axis.is_some() {
                cell = cell
                    .border_l_2()
                    .border_color(rgb([0xfa9494, 0x81dbad, 0x92baff, 0xbbbac7][i]));
            }
            if active.is_some() {
                cell = cell.text_color(rgb(ACCENT));
            }
            let click = tx.clone();
            let variants = f.variants.clone();
            let cell = cell.child(label);
            if read {
                cells = cells.child(cell);
            } else {
                cells = cells.child(
                    cell.id(gpui::SharedString::from(format!(
                        "{}.{}.{i}",
                        g.component, f.path
                    )))
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(0x324454)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.activate(generation, selection, click.clone(), axis, &variants, cx)
                    })),
                );
            }
        }
        let name = div()
            .text_color(rgb(SUB))
            .text_size(px(12.))
            .child(format!("{title}{}", if read { "  · locked" } else { "" }));
        row = if wide {
            row.child(name).child(cells)
        } else {
            row.flex()
                .items_center()
                .child(name.w(px(if read { 95. } else { 72. })))
                .child(cells)
        };
        let mut block = div().child(row);
        if !read
            && let Some((_, _, widget)) = WIDGETS
                .iter()
                .find(|(k, p, _)| *k == g.component && *p == f.path)
        {
            block = block.child(widget(self, &tx, cx));
        }
        block
    }

    /// 依序建立已選節點、共享材質及場景相機。未知群組只顯示鍵與版本。
    pub(super) fn form(&self, index: usize, cx: &mut Context<Self>) -> Div {
        let id = self.project.snapshot().nodes[index].object.id;
        let groups = match self.project.inspect(id) {
            Ok(groups) => groups,
            Err(e) => return div().child(e.to_string()),
        };
        let mut body = div();
        for g in groups {
            let title = match g.component.as_str() {
                "rita.transform" => "Transform · local".into(),
                "rita.mesh_instance" => "Mesh renderer".into(),
                "rita.material" => "Material · shared in scene".into(),
                "rita.camera" => "Scene camera".into(),
                _ => format!("{}  v{}", g.component, g.version),
            };
            body = body.child(
                div()
                    .mt_3()
                    .border_t_1()
                    .border_color(rgb(0x30333e))
                    .pt_2()
                    .pb_1()
                    .text_color(rgb(ACCENT))
                    .child(title),
            );
            if g.fields.is_empty() {
                body = body.child(div().text_color(rgb(SUB)).child("Preserved · read only"));
            }
            for f in &g.fields {
                body = body.child(self.field_row(&g, f, cx));
                if g.component == "rita.transform" && f.path == "translation" {
                    body = body.child(
                        div().flex().gap_1().my_1().children(
                            ["X−", "X+", "Y−", "Y+", "Z−", "Z+"]
                                .into_iter()
                                .enumerate()
                                .map(|(i, title)| {
                                    let tx = self.nudge(
                                        index,
                                        i / 2,
                                        if i % 2 == 0 { -0.25 } else { 0.25 },
                                    );
                                    let generation = self.generation;
                                    div()
                                        .id(("nudge", i))
                                        .flex_1()
                                        .flex()
                                        .justify_center()
                                        .py_1()
                                        .rounded_sm()
                                        .bg(rgb(0x2c3341))
                                        .text_color(rgb(ACCENT))
                                        .cursor_pointer()
                                        .hover(|s| s.bg(rgb(0x254440)))
                                        .child(title)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if this.selected == Selection::Node(id) {
                                                this.draft = None;
                                                this.submit(generation, &tx, cx)
                                            }
                                        }))
                                }),
                        ),
                    );
                }
            }
        }
        body
    }
}

/// 編輯一軸不可改動其他軸，色票必須保留透明度，數值不可注入任意 JSON。
#[test]
fn scalar_and_palette() -> Result<()> {
    assert_eq!(
        input_value(&json!([1, 2, 3]), Some(1), "-1.25")?,
        json!([1, -1.25, 3])
    );
    assert!(input_value(&json!(1), None, "{}").is_err());
    assert_eq!(input_value(&json!("old"), None, "001")?, json!("001"));
    assert!(
        palette(&json!([0., 0., 0., 0.25]))
            .iter()
            .all(|(_, v)| v[3] == 0.25)
    );
    Ok(())
}
