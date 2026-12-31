use super::{Studio, Ui, egui};
use meridian_core::glass;
use meridian_project::studio::Row;

fn number(ui: &mut Ui, value: &mut f64, speed: f64, tip: &str) {
    ui.add(super::exact(value).speed(speed).max_decimals(9))
        .on_hover_text(tip);
}

fn material(ui: &mut Ui, row: &mut Row, i: usize) {
    if row.mirror {
        ui.label("Mirror");
        return;
    }
    egui::ComboBox::from_id_salt(("glass", i))
        .width(110.)
        .selected_text(&row.material)
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut row.material, "AIR".to_owned(), "Air");
            if ui
                .selectable_label(row.material.parse::<f64>().is_ok(), "Fixed index")
                .clicked()
            {
                row.material = "1.5".into();
            }
            for g in glass::CATALOG {
                ui.selectable_value(&mut row.material, g.name.into(), g.name);
            }
        });
}

fn parse_table(text: &str) -> Result<Vec<Row>, String> {
    let mut rows = vec![];
    for (i, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let cells: Vec<_> = line.split_whitespace().collect();
        let error = || {
            format!(
                "Line {} · expected radius, gap, semi-diameter and medium",
                i + 1
            )
        };
        if cells.len() != 4 || rows.len() == 64 {
            return Err(error());
        }
        let value = |column: usize| cells[column].parse::<f64>().map_err(|_| error());
        rows.push(Row {
            radius: value(0)?,
            gap: value(1)?,
            semi: value(2)?,
            material: cells[3].to_owned(),
            ..Default::default()
        });
    }
    if rows.is_empty() {
        return Err("Enter at least one row".into());
    }
    Ok(rows)
}

impl Studio {
    pub(super) fn prescription(&mut self, ui: &mut Ui) {
        let lens = &mut self.doc.lens;
        ui.horizontal_wrapped(|ui| {
            ui.heading("Prescription");
            ui.add(
                egui::TextEdit::singleline(&mut lens.name)
                    .desired_width(185.)
                    .hint_text("Project name"),
            );
            ui.label("Beam Ø");
            number(ui, &mut lens.diameter, 0.05, "Entrance diameter in mm");
            ui.label("mm");
        });
        ui.horizontal_wrapped(|ui| {
            let n = lens.rows.len();
            if ui
                .add_enabled(n < 64, egui::Button::new("+ Insert"))
                .clicked()
            {
                self.row += 1;
                lens.rows.insert(self.row, Row::default());
            }
            if ui.add_enabled(n > 1, egui::Button::new("Remove")).clicked() {
                lens.rows.remove(self.row);
                self.row = self.row.min(lens.rows.len() - 1);
            }
            if ui
                .add_enabled(self.row > 0, egui::Button::new("↑"))
                .clicked()
            {
                lens.rows.swap(self.row, self.row - 1);
                self.row -= 1;
            }
            if ui
                .add_enabled(self.row + 1 < n, egui::Button::new("↓"))
                .clicked()
            {
                lens.rows.swap(self.row, self.row + 1);
                self.row += 1;
            }
            ui.label("Lengths in mm · radius 0 = plane · final gap to detector");
        });
        ui.separator();
        egui::ScrollArea::both()
            .auto_shrink([false, true])
            .id_salt("rows")
            .max_height(306.)
            .show(ui, |ui| {
                egui::Grid::new("studio-rx")
                    .min_col_width(32.)
                    .spacing([14., 6.])
                    .striped(true)
                    .show(ui, |ui| {
                        for label in [
                            "Row",
                            "Radius",
                            "Gap",
                            "Semi-Ø",
                            "Medium after",
                            "Shape",
                            "Action",
                            "Film",
                        ] {
                            ui.strong(label);
                        }
                        ui.end_row();
                        for (i, r) in lens.rows.iter_mut().enumerate() {
                            if ui
                                .selectable_label(i == self.row, format!("{:02}", i + 1))
                                .clicked()
                            {
                                self.row = i;
                            }
                            number(
                                ui,
                                &mut r.radius,
                                0.05,
                                "Signed vertex radius (mm). Zero for a plane.",
                            );
                            number(
                                ui,
                                &mut r.gap,
                                0.02,
                                "Distance to the next vertex or sensor (mm)",
                            );
                            number(ui, &mut r.semi, 0.01, "Clear radius (mm)");
                            material(ui, r, i);
                            ui.label(if r.even != [0.; 3] {
                                "Asphere"
                            } else if r.radius == 0. {
                                "Plane"
                            } else if r.conic != 0. {
                                "Conic"
                            } else {
                                "Sphere"
                            });
                            ui.checkbox(&mut r.mirror, "Reflect");
                            ui.label(format!("{}", r.layers.len()));
                            ui.end_row();
                        }
                    });
            });
        ui.separator();
        let row = &mut lens.rows[self.row];
        ui.horizontal_wrapped(|ui| {
            ui.heading(format!("Surface {}", self.row + 1));
            ui.label(if row.mirror {
                "Ideal mirror · following axis folds with the reflection"
            } else {
                "Refract · local coordinates carry through following rows"
            });
            if !row.mirror
                && let Ok(mut n) = row.material.parse::<f64>()
            {
                ui.label("Index");
                if ui
                    .add(
                        super::exact(&mut n)
                            .speed(0.001)
                            .range(1.0..=10.0)
                            .max_decimals(9),
                    )
                    .changed()
                {
                    row.material = n.to_string();
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Decenter X / Y");
            for x in &mut row.shift {
                number(ui, x, 0.01, "Decenter before rotation (mm)");
            }
            ui.label("mm      Tilt X / Y");
            for x in &mut row.tilt {
                number(ui, x, 0.05, "Intrinsic X then Y (degrees)");
            }
            ui.label("°");
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Conic K");
            number(ui, &mut row.conic, 0.01, "Conic constant");
            for (c, name) in row.even.iter_mut().zip(["A₄", "A₆", "A₈"]) {
                ui.label(name);
                ui.add(
                    super::exact(c)
                        .speed(1e-9)
                        .max_decimals(16)
                        .custom_formatter(|x, _| format!("{x:e}")),
                )
                .on_hover_text("Extra sag in mm = A₄r⁴ + A₆r⁶ + A₈r⁸, r in mm");
            }
        });
        if !row.mirror {
            ui.collapsing(
                format!("Glass catalog · {} entries", glass::CATALOG.len()),
                |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Find");
                        ui.text_edit_singleline(&mut self.query);
                        ui.label(format!("Apply to surface {}", self.row + 1));
                    });
                    let q = self.query.trim().to_ascii_uppercase();
                    egui::ScrollArea::vertical()
                        .id_salt("catalog")
                        .max_height(164.)
                        .show(ui, |ui| {
                            for g in glass::CATALOG
                                .into_iter()
                                .filter(|g| g.name.to_ascii_uppercase().contains(&q))
                            {
                                let nd = g.index(glass::D_M).unwrap();
                                let vd = (nd - 1.)
                                    / (g.index(glass::F_M).unwrap() - g.index(glass::C_M).unwrap());
                                let [lo, hi] = g.wavelength_range_m.map(|v| v * 1e9);
                                let label = format!(
                                    "{:<14}   n_d {nd:.6}    V_d {vd:.2}    {lo:.0}–{hi:.0} nm",
                                    g.name
                                );
                                if ui
                                    .selectable_label(
                                        row.material == g.name,
                                        egui::RichText::new(label).monospace(),
                                    )
                                    .clicked()
                                {
                                    row.material = g.name.into();
                                }
                            }
                        });
                },
            );
        }
        ui.collapsing("Paste a table of spherical surfaces",|ui|{
            ui.label("One surface per line · radius, gap, semi-diameter, medium · space or tab separated. Replaces rows only.");
            ui.add(egui::TextEdit::multiline(&mut self.paste).code_editor().desired_width(f32::INFINITY).desired_rows(4).hint_text("0 1 5 AIR\n50 4 8 N-BK7\n-50 48 8 AIR"));
            if ui.button("Replace rows").clicked(){
                let result=parse_table(&self.paste).and_then(|rows|{
                    let mut trial=lens.clone();trial.rows=rows;trial.validate()?;Ok(trial)
                });
                match result{Ok(new)=>{*lens=new;self.row=0;self.paste.clear();},Err(e)=>self.message=e}
            }
        });
    }
    pub(super) fn spectrum(&mut self, ui: &mut Ui) {
        let lens = &mut self.doc.lens;
        ui.heading("Field angles & spectral lines");
        ui.label("Light travels toward +Y at positive field. Weights are relative incident energies. Select a row to inspect it in the analysis tabs.");
        ui.add_space(12.);
        ui.horizontal_wrapped(|ui| {
            if ui.button("0°, 4°, 8°").clicked() {
                lens.fields = vec![[0., 1.], [4., 1.], [8., 1.]];
                self.doc.field = 0;
            }
            if ui.button("F / d / C").clicked() {
                lens.lines = vec![[486.1327, 1.], [587.5618, 2.], [656.2725, 1.]];
                self.doc.line = 1;
            }
        });
        ui.separator();
        entries(
            ui,
            "Field",
            &mut lens.fields,
            &mut self.doc.field,
            "Angle (°)",
            [0., 1.],
        );
        ui.add_space(14.);
        entries(
            ui,
            "Line",
            &mut lens.lines,
            &mut self.doc.line,
            "Wavelength (nm)",
            [550., 1.],
        );
    }
}
fn entries(
    ui: &mut Ui,
    name: &str,
    values: &mut Vec<[f64; 2]>,
    selected: &mut usize,
    units: &str,
    default: [f64; 2],
) {
    let mut remove = None;
    let n = values.len();
    egui::Grid::new(name)
        .striped(true)
        .min_col_width(80.)
        .show(ui, |ui| {
            for t in [name, units, "Weight"] {
                ui.strong(t);
            }
            ui.end_row();
            for (i, [v, w]) in values.iter_mut().enumerate() {
                ui.selectable_value(selected, i, (i + 1).to_string());
                number(ui, v, 0.05, units);
                number(ui, w, 0.01, "Relative weight");
                if ui.add_enabled(n > 1, egui::Button::new("Remove")).clicked() {
                    remove = Some(i)
                }
                ui.end_row();
            }
        });
    if let Some(i) = remove {
        values.remove(i);
        if *selected > i || *selected >= values.len() {
            *selected -= 1;
        }
    }
    if ui
        .add_enabled(
            n < 16,
            egui::Button::new(format!("+ Add {}", name.to_lowercase())),
        )
        .clicked()
    {
        values.push(default);
        *selected = n;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn optional_bulk_entry() {
        assert_eq!(
            parse_table("0\t1 5 AIR\n50 5 10 N-BK7\n-50 49 10 AIR").unwrap()[1].radius,
            50.
        );
        assert!(parse_table("0 5 10").is_err());
    }
}
