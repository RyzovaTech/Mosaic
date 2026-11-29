use eframe::egui;
use mosaic_core::{DocumentId, Project, Workspace};

#[derive(Default)]
struct Mosaic {
    project: Project,
    rename: Option<(DocumentId, String)>,
    message: String,
}

impl Mosaic {
    fn new_document(&mut self) {
        if let Err(err) = self.project.create(self.project.active_workspace()) {
            self.message = format!("Could not create tab: {err:?}");
        }
    }
}

impl eframe::App for Mosaic {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::TopBottomPanel::top("workspaces").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Mosaic");
                ui.label("Phase 1 · workspace shell");
            });
            egui::ScrollArea::horizontal().id_salt("main-tabs").show(ui, |ui| {
                ui.horizontal(|ui| {
                    for workspace in Workspace::ALL {
                        let label = format!("{} ({})", workspace.name(), self.project.documents(workspace).len());
                        if ui.selectable_label(self.project.active_workspace() == workspace, label).clicked() {
                            self.project.switch(workspace);
                        }
                    }
                });
            });
        });
        let workspace = self.project.active_workspace();
        egui::TopBottomPanel::top("documents").show(ctx, |ui| {
            let documents = self.project.documents(workspace).to_vec();
            let active = self.project.active_document(workspace);
            ui.horizontal(|ui| {
                if ui.button("+ New tab").clicked() { self.new_document(); }
                egui::ScrollArea::horizontal().id_salt("document-tabs").show(ui, |ui| {
                    ui.horizontal(|ui| {
                        for doc in documents {
                            ui.push_id(doc.id.value(), |ui| {
                                if ui.selectable_label(active == Some(doc.id), &doc.title).clicked() {
                                    let _ = self.project.focus(doc.id);
                                }
                                if ui.small_button("Rename").clicked() { self.rename = Some((doc.id, doc.title.clone())); }
                                if ui.small_button("×").on_hover_text("Close tab (shell metadata only)").clicked() {
                                    let _ = self.project.close(doc.id);
                                    if self.rename.as_ref().map(|r| r.0) == Some(doc.id) { self.rename = None; }
                                }
                            });
                        }
                    });
                });
            });
        });
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label("Local session · no accounts or network services");
                ui.separator();
                ui.label("0 creative engines attached · tabs are not saved");
                if !self.message.is_empty() { ui.label(&self.message); }
            });
        });
        egui::SidePanel::left("tools").default_width(140.0).show(ctx, |ui| {
            ui.heading("Tools");
            ui.label("Planned engine tools");
            ui.separator();
            for tool in workspace.tools() { ui.add_enabled(false, egui::Button::new(*tool)); }
            ui.separator();
            ui.label("Tools activate after an engine adapter is integrated.");
        });
        egui::SidePanel::right("registry").default_width(240.0).show(ctx, |ui| {
            ui.heading("Project documents");
            ui.label("Shared across workspaces");
            ui.separator();
            let docs: Vec<_> = self.project.all_documents().cloned().collect();
            egui::ScrollArea::vertical().show(ui, |ui| {
                if docs.is_empty() { ui.label("Create a tab to add a document reference."); }
                for doc in docs {
                    let label = format!("{} · {}", doc.owner.name(), doc.title);
                    if ui.button(label).on_hover_text("Open original workspace").clicked() { let _ = self.project.focus(doc.id); }
                }
            });
            ui.separator();
            ui.label("Live Linking: not implemented yet");
        });
        let workspace = self.project.active_workspace();
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading(format!("{} workspace", workspace.name()));
            ui.separator();
            if let Some(doc) = self.project.active_document(workspace).and_then(|id| self.project.document(id)) {
                ui.heading(&doc.title);
                ui.label(format!("Session document ID: {}", doc.id.value()));
                ui.add_space(24.0);
                ui.label("Engine not attached. This is a document tab, not a native creative file.");
            } else {
                ui.label("No document is open in this workspace.");
                if ui.button("Create document tab").clicked() { self.new_document(); }
            }
        });
        if let Some((id, mut name)) = self.rename.take() {
            let mut open = true;
            let mut apply = false;
            let mut cancel = false;
            egui::Window::new("Rename document tab").open(&mut open).collapsible(false).show(ctx, |ui| {
                ui.text_edit_singleline(&mut name);
                ui.horizontal(|ui| {
                    apply = ui.button("Apply").clicked();
                    cancel = ui.button("Cancel").clicked();
                });
            });
            if open && !cancel {
                if apply {
                    match self.project.rename(id, &name) {
                        Ok(()) => self.message.clear(),
                        Err(err) => { self.message = format!("Rename failed: {err:?}"); self.rename = Some((id, name)); }
                    }
                } else { self.rename = Some((id, name)); }
            }
        }
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1150.0, 760.0]).with_min_inner_size([760.0, 480.0]),
        ..Default::default()
    };
    eframe::run_native("Mosaic — Experimental workspace", options, Box::new(|cc| {
        cc.egui_ctx.set_visuals(egui::Visuals::dark());
        Ok(Box::new(Mosaic::default()))
    }))
}
