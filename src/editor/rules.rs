// A rule project is ordinary AssemblyScript. Only edit through the visual
// controls if the complete generated text still matches its description.
use super::*;
use serde::{Deserialize, Serialize};

const TRIGGERS: [&str; 12] = [
    "Always", "UP", "LEFT", "DOWN", "RIGHT", "A", "B", "X", "Y", "L1", "R1", "START",
];
const ACTIONS: [&str; 8] = [
    "move", "jump", "turn", "flip", "smash", "drop", "follow", "remove",
];
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq)]
pub(super) struct Rule {
    when: usize,
    held: bool,
    id: i32,
    action: usize,
    asset: usize,
}
fn source(rules: &[Rule]) -> String {
    let mut text=format!("// Voxamatic rules {}\nimport * as vx from \"./vox\";\nexport function update(): void {{\n",serde_json::to_string(rules).unwrap());
    for r in rules {
        let test = if r.when == 0 {
            String::new()
        } else {
            format!(
                "if (vx.{}(vx.{})) ",
                if r.held { "held" } else { "pressed" },
                TRIGGERS[r.when]
            )
        };
        let param = if r.action == 5 {
            r.asset.to_string()
        } else {
            String::new()
        };
        text.push_str(&format!(
            "  {test}vx.body({}).{}({param});\n",
            r.id, ACTIONS[r.action]
        ));
    }
    text.push_str("}\n");
    text
}
#[cfg(any(test, target_arch = "wasm32"))]
pub(super) fn starter() -> String {
    let base = Rule {
        when: 0,
        held: false,
        id: 1,
        action: 0,
        asset: 1,
    };
    source(&[
        base,
        Rule {
            when: 10,
            action: 1,
            ..base
        },
        Rule {
            when: 5,
            action: 4,
            ..base
        },
        Rule { action: 6, ..base },
    ])
}
pub(super) fn parse(text: &str) -> Option<Vec<Rule>> {
    let rules: Vec<Rule> =
        serde_json::from_str(text.lines().next()?.strip_prefix("// Voxamatic rules ")?).ok()?;
    if rules
        .iter()
        .all(|r| r.when < TRIGGERS.len() && r.action < ACTIONS.len() && r.id > 0)
        && text == source(&rules)
    {
        Some(rules)
    } else {
        None
    }
}
impl Studio {
    pub(super) fn rules_panel(&mut self, ui: &mut Ui, mut rules: Vec<Rule>) {
        ui.label("Rules run in order, once per tick. Editing the generated source switches to text mode.");
        let old = rules.clone();
        ScrollArea::vertical().show(ui, |ui| {
            let mut delete = None;
            for (i, r) in rules.iter_mut().enumerate() {
                ui.push_id(i, |ui| {
                    ui.group(|ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.colored_label(TEAL, format!("{}", i + 1));
                            ComboBox::from_id_salt("when")
                                .selected_text(TRIGGERS[r.when])
                                .show_ui(ui, |ui| {
                                    for (k, t) in TRIGGERS.iter().enumerate() {
                                        ui.selectable_value(&mut r.when, k, *t);
                                    }
                                });
                            if r.when != 0 {
                                ui.checkbox(&mut r.held, "Held");
                            }
                            if ui.button("Delete").clicked() {
                                delete = Some(i);
                            }
                        });
                        ui.horizontal_wrapped(|ui| {
                            ComboBox::from_id_salt("body")
                                .selected_text(format!("Body #{}", r.id))
                                .show_ui(ui, |ui| {
                                    for o in &self.scene.objects {
                                        ui.selectable_value(
                                            &mut r.id,
                                            o.info.id,
                                            format!(
                                                "#{} {} {}",
                                                o.info.id,
                                                o.info.name,
                                                self.scene.assets[o.asset].name
                                            ),
                                        );
                                    }
                                });
                            ComboBox::from_id_salt("action")
                                .selected_text(ACTIONS[r.action])
                                .show_ui(ui, |ui| {
                                    for (k, t) in ACTIONS.iter().enumerate() {
                                        ui.selectable_value(&mut r.action, k, *t);
                                    }
                                });
                            if r.action == 5 {
                                ui.add(
                                    DragValue::new(&mut r.asset)
                                        .range(0..=self.scene.assets.len() - 1)
                                        .prefix("Asset "),
                                );
                            }
                            if !self.scene.objects.iter().any(|p| p.info.id == r.id) {
                                ui.colored_label(PINK, "Missing object");
                            }
                        });
                    });
                });
            }
            if let Some(i) = delete {
                rules.remove(i);
            }
            if ui.button("+ Rule").clicked() {
                if let Some(o) = self.scene.objects.first() {
                    rules.push(Rule {
                        when: 5,
                        held: false,
                        id: o.info.id,
                        action: 2,
                        asset: 0,
                    });
                }
            }
        });
        if rules != old {
            self.source.text = source(&rules);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preserves_user_code() {
        assert_eq!(parse(&starter()).unwrap().len(), 4);
        assert!(parse(&(starter() + "// hand-written edit")).is_none());
    }
}
