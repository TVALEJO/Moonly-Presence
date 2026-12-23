//! Decide qué perfil y qué textos se envían en cada momento, y la página de reglas.
use super::App;
use super::widgets::{edit, group, heading, icon, icon_button, muted, option, select};
use crate::activity::now_ms;
use crate::automatic::{self, Rule, Trigger};
use crate::live::{self, Needs};
use crate::model::Form;
use crate::theme;
use chrono::Local;
use eframe::egui::{Align, ComboBox, Context, Layout, RichText, Ui, vec2};
use std::time::{Duration, Instant};

/// Discord admite unos 5 cambios cada 20 segundos.
const GAP: Duration = Duration::from_secs(15);

#[derive(Clone, Copy, PartialEq, Eq)]
enum TriggerKind {
    App,
    Hours,
}

/// Lo que se está enviando ahora.
pub(super) struct Live {
    /// Regla que manda y copia de su perfil, para no enviar cambios a medio escribir.
    rule: Option<(Rule, Form)>,
    since: Instant,
    last: Form,
    /// Hasta entonces no se envían cambios de texto.
    pub(super) next_at: Instant,
    /// Lectura del equipo que había al empezar; la siguiente se envía sin esperar.
    reading: u64,
    settled: bool,
}

/// Dos reglas con la misma clave no reinician las frases ni el contador.
fn key(rule: &Rule) -> (&str, &str) {
    match &rule.when {
        Trigger::App { exe, .. } => (&rule.profile, exe),
        Trigger::Hours { .. } => (&rule.profile, ""),
    }
}

impl App {
    fn wanted(&self) -> bool {
        self.service
            .as_ref()
            .is_some_and(|service| service.status().wanted())
    }

    pub(super) fn active_rule(&self) -> Option<&(Rule, Form)> {
        self.live.as_ref()?.rule.as_ref()
    }

    pub(super) fn profile_is_valid(&self, name: &str) -> bool {
        self.data
            .profiles
            .get(name)
            .is_some_and(|form| self.check(form, now_ms()).is_empty())
    }

    fn pick_rule(&self) -> Option<(Rule, Form)> {
        let current = self.active_rule().map(|(rule, _)| rule.profile.as_str());
        let (_, facts) = self.sampler.facts();
        let usable =
            self.settings.active_rules().iter().filter(|rule| {
                current == Some(&rule.profile) || self.profile_is_valid(&rule.profile)
            });
        let rule = automatic::active(usable, &facts.apps, Local::now().time())?;
        Some((rule.clone(), self.data.profiles.get(&rule.profile)?.clone()))
    }

    fn compose(&self, rule: Option<&(Rule, Form)>, since: Instant) -> Option<Form> {
        let (form, game) = match rule {
            Some((rule, form)) => (form, rule.game()),
            None => (self.base.as_ref()?, ""),
        };
        let (_, facts) = self.sampler.facts();
        let form = live::resolve(form, &facts, game, since.elapsed(), Local::now());
        Some(self.settings.outgoing(&form))
    }

    /// Envía el perfil elegido, que ya está validado.
    pub(super) fn activate(&mut self) {
        let wanted = self.wanted();
        if !wanted {
            self.live = None;
        }
        // Si se está retocando el perfil de la regla activa, el normal sigue siendo el de antes.
        let retouching = self
            .active_rule()
            .is_some_and(|(rule, _)| rule.profile == self.data.current);
        if !retouching || self.base.is_none() {
            self.base = Some(self.data.form().clone());
            self.base_name = self.data.current.clone();
        }
        let rule = self.pick_rule();
        self.send(rule, !wanted);
    }

    fn send(&mut self, rule: Option<(Rule, Form)>, connect: bool) {
        let now = Instant::now();
        let same = self.live.as_ref().filter(|live| {
            live.rule.as_ref().map(|(rule, _)| key(rule))
                == rule.as_ref().map(|(rule, _)| key(rule))
        });
        let since = same.map_or(now, |live| live.since);
        let Some(form) = self.compose(rule.as_ref(), since) else {
            return;
        };
        let Some(service) = &self.service else { return };
        if connect {
            service.connect(form.clone());
        } else {
            service.update(form.clone());
        }
        self.live = Some(Live {
            rule,
            since,
            last: form,
            next_at: now + GAP,
            reading: self.sampler.facts().0,
            settled: false,
        });
    }

    /// Se llama en cada vuelta, también con la ventana oculta.
    pub(super) fn automate(&mut self, ctx: &Context) {
        let wanted = self.wanted();
        let mut needs = Needs::default();
        if wanted {
            for rule in self.settings.active_rules() {
                match rule.when {
                    Trigger::App { .. } => needs.apps = true,
                    Trigger::Hours { .. } => needs.clock = true,
                }
            }
            let form = self.active_rule().map(|(_, form)| form);
            if let Some(form) = form.or(self.base.as_ref()) {
                needs.add_form(form);
            }
        }
        if !self.hidden {
            // Para la vista previa.
            needs.add_form(self.data.form());
        }
        self.sampler.set_needs(needs);
        if !wanted || self.live.is_none() {
            return;
        }

        let picked = self.pick_rule();
        let picked_key = picked.as_ref().map(|(rule, _)| key(rule));
        if picked_key != self.active_rule().map(|(rule, _)| key(rule)) {
            self.send(picked, false);
            return;
        }
        let reading = self.sampler.facts().0;
        if let Some(live) = &mut self.live {
            // Puede haber cambiado el nombre del juego; el perfil sigue siendo la copia.
            if let (Some((rule, _)), Some((new, _))) = (&mut live.rule, picked) {
                *rule = new;
            }
            if !live.settled && reading > live.reading {
                live.settled = true;
                live.next_at = Instant::now();
            }
        }
        let form = self
            .live
            .as_ref()
            .and_then(|live| self.compose(live.rule.as_ref(), live.since));
        let (Some(live), Some(form), Some(service)) = (&mut self.live, form, &self.service) else {
            return;
        };
        if form != live.last {
            let now = Instant::now();
            if now >= live.next_at {
                service.refresh(form.clone());
                live.last = form;
                live.next_at = now + GAP;
            } else {
                ctx.request_repaint_after(live.next_at - now);
            }
        }
    }

    /// Formulario actual tal como se vería ahora.
    pub(super) fn preview(&self) -> Form {
        let game = self
            .active_rule()
            .map_or("tu juego", |(rule, _)| rule.game());
        let since = self.live.as_ref().map_or(self.opened, |live| live.since);
        let (_, facts) = self.sampler.facts();
        live::resolve(
            self.data.form(),
            &facts,
            game,
            since.elapsed(),
            Local::now(),
        )
    }

    pub(super) fn active_notice(&self) -> Option<String> {
        if !self.wanted() {
            return None;
        }
        let (rule, _) = self.active_rule()?;
        let reason = match &rule.when {
            Trigger::App { exe, .. } => format!("{} está abierto", exe.trim()),
            Trigger::Hours { from, to } => format!("son entre las {from} y las {to}"),
        };
        Some(format!(
            "Activo ahora: «{}», porque {reason}.",
            rule.profile
        ))
    }

    pub(super) fn automatic_page(&mut self, ui: &mut Ui) {
        let before = self.settings.clone();
        heading(
            ui,
            icon::AUTOMATIC,
            theme::AMBER,
            "Cambios automáticos",
            19.0,
        );
        ui.add_space(10.0);
        group().show(ui, |ui| {
            option(
                ui,
                &mut self.settings.automatic,
                "Cambiar de perfil automáticamente",
                "Funciona mientras estás conectado. Si se cumplen varias reglas, manda la que esté más arriba. Cuando no se cumple ninguna, vuelve el perfil que conectaste.",
            );
        });
        ui.add_space(10.0);
        let mut rules = std::mem::take(&mut self.settings.rules);
        let mut moved = None;
        let mut removed = None;
        let count = rules.len();
        for (index, rule) in rules.iter_mut().enumerate() {
            ui.push_id(index, |ui| {
                group().show(ui, |ui| {
                    let row = vec2(ui.available_width(), 30.0);
                    ui.allocate_ui_with_layout(row, Layout::right_to_left(Align::Center), |ui| {
                        if icon_button(ui, true, icon::DELETE, "Quitar regla").clicked() {
                            removed = Some(index);
                        }
                        let last = index + 1 == count;
                        if icon_button(ui, !last, icon::DOWN, "Bajar").clicked() {
                            moved = Some((index, index + 1));
                        }
                        if icon_button(ui, index > 0, icon::UP, "Subir").clicked() {
                            moved = Some((index, index - 1));
                        }
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            let title = format!("Regla {}", index + 1);
                            ui.label(RichText::new(title).font(theme::bold(14.0)));
                        });
                    });
                    self.rule_fields(ui, rule);
                });
            });
            ui.add_space(10.0);
        }
        if let Some((from, to)) = moved {
            rules.swap(from, to);
        }
        if let Some(index) = removed {
            rules.remove(index);
        }
        if ui.button("Añadir regla").clicked() {
            rules.push(Rule {
                profile: self.data.current.clone(),
                when: Trigger::App {
                    exe: String::new(),
                    name: String::new(),
                },
            });
        }
        self.settings.rules = rules;
        ui.add_space(8.0);
        ui.label(muted(
            "Moonly Presence solo mira los nombres de los programas abiertos, y solo si tienes reglas de este tipo. No toca los juegos.",
        ));
        if self.settings != before {
            self.save_failed = self.settings.save(&self.folder).is_err();
        }
    }

    fn rule_fields(&mut self, ui: &mut Ui, rule: &mut Rule) {
        ui.columns(2, |c| {
            let mut kind = match rule.when {
                Trigger::App { .. } => TriggerKind::App,
                Trigger::Hours { .. } => TriggerKind::Hours,
            };
            let before = kind;
            select(
                &mut c[0],
                "Cuando",
                &mut kind,
                &[
                    (TriggerKind::App, "Un programa esté abierto"),
                    (TriggerKind::Hours, "Sea entre dos horas"),
                ],
            );
            if kind != before {
                rule.when = match kind {
                    TriggerKind::App => Trigger::App {
                        exe: String::new(),
                        name: String::new(),
                    },
                    TriggerKind::Hours => Trigger::Hours {
                        from: "22:00".into(),
                        to: "06:00".into(),
                    },
                };
            }
            let label = c[1].label(muted("Usar el perfil"));
            ComboBox::from_id_salt("perfil de la regla")
                .width(c[1].available_width())
                .selected_text(&rule.profile)
                .truncate()
                .show_ui(&mut c[1], |ui| {
                    for name in self.data.profiles.keys() {
                        ui.selectable_value(&mut rule.profile, name.clone(), name);
                    }
                })
                .response
                .labelled_by(label.id);
        });
        match &mut rule.when {
            Trigger::App { exe, name } => {
                ui.columns(2, |c| {
                    let label = c[0].label(muted("Programa"));
                    c[0].horizontal(|ui| {
                        let width = (ui.available_width() - 70.0).max(60.0);
                        ui.add(
                            edit(exe)
                                .desired_width(width - 20.0)
                                .hint_text(muted("cod.exe")),
                        )
                        .labelled_by(label.id);
                        let menu = ui.menu_button("Elegir", |ui| {
                            if self.programs.is_empty() {
                                ui.label(muted("No hay programas con ventana."));
                            }
                            for program in &self.programs {
                                if ui.button(program).clicked() {
                                    *exe = program.clone();
                                    ui.close();
                                }
                            }
                        });
                        if menu.response.clicked() {
                            self.programs = automatic::with_window();
                        }
                    });
                    let label = c[1].label(muted("Nombre que mostrará {juego}"));
                    c[1].add(edit(name).hint_text(muted("Opcional")))
                        .labelled_by(label.id);
                });
            }
            Trigger::Hours { from, to } => {
                ui.columns(2, |c| {
                    for (ui, (text, value)) in c.iter_mut().zip([("Desde", from), ("Hasta", to)]) {
                        let label = ui.label(muted(text));
                        ui.add(edit(value).hint_text(muted("22:00")))
                            .labelled_by(label.id);
                    }
                });
            }
        }
        let problem = rule.error().map(str::to_owned).or_else(|| {
            (!self.profile_is_valid(&rule.profile)).then(|| {
                format!(
                    "Al perfil «{}» le falta algo: ábrelo y pulsa Conectar para ver qué.",
                    rule.profile
                )
            })
        });
        if let Some(problem) = problem {
            ui.label(RichText::new(problem).small().color(theme::WAIT));
        }
        ui.add_space(4.0);
    }
}
