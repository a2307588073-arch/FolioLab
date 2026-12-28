use super::*;
mod ai_flow;
mod groups;

struct TestProfile(PathBuf);

impl TestProfile {
    fn create() -> Self {
        Self(std::env::temp_dir().join(format!("lpv-test-{}", uuid::Uuid::new_v4())))
    }

    fn open(&self) -> PaperApp {
        PaperApp::open_library(self.0.clone()).unwrap()
    }
}

impl Drop for TestProfile {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn edit_save_reopen_keeps_details_collections_and_citations() {
    let profile = TestProfile::create();
    {
        let mut app = profile.open();
        app.create_empty_paper().unwrap();
        app.new_collection = "Photon counting".into();
        app.add_collection().unwrap();
        let paper = app.selected.as_mut().unwrap();
        paper.title = "单光子成像".into();
        paper.authors = "Zhang, Mei".into();
        paper.notes = "my working notes".into();
        paper.tags = "SPAD, camera".into();
        paper.collection_ids = vec![app.collections[0].id];
        let id = paper.id;
        app.save_selected().unwrap();
        app.save_doc_registry("test.docx", &HashMap::from([(id, 3)]), false);
        app.target_engine = TargetEngine::MsWord;
        app.save_prefs();
    }
    let app = profile.open();
    let paper = app.selected.as_ref().unwrap();
    assert_eq!(paper.title, "单光子成像");
    assert_eq!(paper.notes, "my working notes");
    assert_eq!(paper.collection_ids, vec![app.collections[0].id]);
    assert_eq!(app.tags.len(), 2);
    assert_eq!(app.target_engine, TargetEngine::MsWord);
    assert_eq!(app.load_doc_registry("test.docx").get(&paper.id), Some(&3));
    assert!(endnote_enw_for(paper).contains("单光子成像"));
}

#[test]
fn library_frames_draw_in_both_themes_and_all_three_modes() {
    let profile = TestProfile::create();
    let mut app = profile.open();
    app.create_empty_paper().unwrap();
    let ctx = egui::Context::default();
    for dark in [false, true] {
        app.dark_mode = dark;
        for mode in [AppMode::Details, AppMode::InsertCitation] {
            app.app_mode = mode;
            app.show_settings_modal = false;
            let frame = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1280.0, 800.0),
                    )),
                    ..Default::default()
                },
                |ctx| app.draw_frame(ctx),
            );
            assert!(frame.shapes.len() > 10);
            if let Some(panel) = egui::panel::PanelState::load(&ctx, egui::Id::new("collections")) {
                assert!(
                    panel.rect.width() <= app.left_sidebar_width + 0.5,
                    "left sidebar overflowed exact_width ({} > {}), which would leave an unpainted gap!",
                    panel.rect.width(),
                    app.left_sidebar_width
                );
            }
        }
        app.show_settings_modal = true;
        for tab in [
            SettingsTab::General,
            SettingsTab::Profile,
            SettingsTab::WordCraft,
            SettingsTab::EndNote,
            SettingsTab::Ai,
            SettingsTab::Storage,
        ] {
            app.settings_tab = tab;
            let frame = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1280.0, 800.0),
                    )),
                    ..Default::default()
                },
                |ctx| app.draw_frame(ctx),
            );
            assert!(frame.shapes.len() > 10);
            if let Some(panel) = egui::panel::PanelState::load(&ctx, egui::Id::new("collections")) {
                assert!(
                    panel.rect.width() <= app.left_sidebar_width + 0.5,
                    "left sidebar overflowed exact_width ({} > {}), which would leave an unpainted gap!",
                    panel.rect.width(),
                    app.left_sidebar_width
                );
            }
        }
    }
}

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/two-pages.pdf")
}

fn frame(app: &mut PaperApp, ctx: &egui::Context, events: Vec<egui::Event>) -> egui::FullOutput {
    ctx.run(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1440., 900.),
            )),
            events,
            ..Default::default()
        },
        |ctx| app.draw_frame(ctx),
    )
}

fn pointer(pos: egui::Pos2, pressed: bool) -> Vec<egui::Event> {
    vec![
        egui::Event::PointerMoved(pos),
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        },
    ]
}

#[test]
fn import_double_click_annotate_and_reopen_preserve_page_and_author() {
    use crate::reader::ReaderAction;
    let profile = TestProfile::create();
    let mut app = profile.open();
    app.language = Language::English;
    let identity = app.identity.clone();
    let ctx = egui::Context::default();
    app.queue_import(vec![fixture(), fixture()]);
    let until = Instant::now() + Duration::from_secs(15);
    while app.import_rx.is_some() {
        app.poll_import(&ctx);
        assert!(Instant::now() < until, "import did not finish");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(app.papers.len(), 1, "{}", app.notice);
    frame(&mut app, &ctx, vec![]);
    let output = frame(&mut app, &ctx, vec![]);
    let point = output
        .shapes
        .iter()
        .find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.text() == app.papers[0].title => {
                Some(t.visual_bounding_rect().center())
            }
            _ => None,
        })
        .expect("visible paper");
    for _ in 0..2 {
        frame(&mut app, &ctx, pointer(point, true));
        frame(&mut app, &ctx, pointer(point, false));
    }
    assert!(app.reader.is_some(), "double click must open reader");
    let hash = app.reader.as_ref().unwrap().view.paper_sha256.clone();
    assert_eq!(hash, pdf_tools::file_hash(&fixture()).unwrap());
    if cfg!(all(windows, target_arch = "x86_64")) || std::env::var_os("LPV_TEST_PDFIUM").is_some() {
        let deadline = Instant::now() + Duration::from_secs(10);
        let page = loop {
            let output = frame(&mut app, &ctx, vec![]);
            if let Some(rect) = output.shapes.iter().find_map(|s| match &s.shape {
                egui::Shape::Mesh(m) if m.calc_bounds().height() > 600. => Some(m.calc_bounds()),
                _ => None,
            }) {
                break rect;
            }
            assert!(Instant::now() < deadline, "PDF image missing");
            std::thread::sleep(Duration::from_millis(10));
        };
        assert_eq!(app.reader.as_ref().unwrap().view.page_count, 2);
        let a = page.left_top() + egui::vec2(70., 80.);
        let b = a + egui::vec2(160., 2.);
        // In default Browse (Pan) mode, dragging selects text; pressing Ctrl+H applies highlight
        frame(&mut app, &ctx, pointer(a, true));
        frame(&mut app, &ctx, vec![egui::Event::PointerMoved(b)]);
        frame(&mut app, &ctx, pointer(b, false));
        frame(
            &mut app,
            &ctx,
            vec![egui::Event::Key {
                key: egui::Key::H,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::CTRL,
            }],
        );
        assert_eq!(
            app.reader.as_ref().unwrap().annotations.len(),
            1,
            "browse select + Ctrl+H creates highlight"
        );
        // Ctrl+Z undoes, Ctrl+Y redoes
        frame(
            &mut app,
            &ctx,
            vec![egui::Event::Key {
                key: egui::Key::Z,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::CTRL,
            }],
        );
        assert_eq!(app.reader.as_ref().unwrap().annotations.len(), 0, "Ctrl+Z undoes highlight");
        frame(
            &mut app,
            &ctx,
            vec![egui::Event::Key {
                key: egui::Key::Y,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::CTRL,
            }],
        );
        let marks = &app.reader.as_ref().unwrap().annotations;
        assert_eq!(marks.len(), 1, "Ctrl+Y redoes highlight");
        assert!(marks[0].selected_text.contains("Test"), "{:?}", marks[0]);
    }
    let annotation = crate::models::PdfAnnotation {
        id: uuid::Uuid::new_v4().to_string(),
        paper_sha256: hash.clone(),
        group_id: None,
        page_index: 1,
        kind: "note".into(),
        color: "#FDE047".into(),
        rects: vec![crate::models::NormRect {
            x: 0.2,
            y: 0.2,
            w: 0.02,
            h: 0.02,
        }],
        selected_text: String::new(),
        comment: "Recheck method".into(),
        author_id: identity.user_id.clone(),
        author_name: identity.user_name.clone(),
        author_color: identity.user_color.clone(),
        version: 1,
        updated_at: crate::models::now(),
        deleted_at: None,
    };
    app.reader_actions(ReaderAction {
        new_annotation: Some(annotation.clone()),
        page_changed: Some(1),
        close_reader: true,
        ..Default::default()
    })
    .unwrap();
    drop(app);
    let mut app = profile.open();
    assert_eq!(app.identity.user_id, identity.user_id);
    let paper = app.papers[0].clone();
    assert_eq!(paper.current_page, 2);
    assert_eq!(paper.reading_status, "Reading");
    app.open_paper(&paper).unwrap();
    let reader = app.reader.as_ref().unwrap();
    assert_eq!(reader.view.current_page, 1);
    assert_eq!(reader.annotations.last().unwrap().comment, "Recheck method");
    app.reader_actions(ReaderAction {
        delete_annotation_id: Some(annotation.id.clone()),
        ..Default::default()
    })
    .unwrap();
    assert!(database::annotations(&app.db, &hash, None)
        .unwrap()
        .iter()
        .all(|a| a.id != annotation.id));
}

fn click_named(app: &mut PaperApp, ctx: &egui::Context, label: &str) {
    let _ = frame(app, ctx, vec![]);
    let seen = frame(app, ctx, vec![]);
    let point = seen
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.text() == label => {
                Some(t.visual_bounding_rect().center())
            }
            _ => None,
        })
        .min_by(|a, b| a.y.total_cmp(&b.y))
        .unwrap_or_else(|| panic!("not found: {label}"));
    let _ = frame(app, ctx, vec![egui::Event::PointerMoved(point)]);
    let _ = frame(app, ctx, pointer(point, true));
    let _ = frame(app, ctx, pointer(point, false));
}

#[cfg(all(windows, target_arch = "x86_64"))]
#[test]
fn mouse_tools_write_all_five_kinds_and_edit_a_sticky_note() {
    let profile = TestProfile::create();
    let mut app = profile.open();
    app.language = Language::English;
    let ctx = egui::Context::default();
    app.queue_import(vec![fixture()]);
    let deadline = Instant::now() + Duration::from_secs(12);
    while app.import_rx.is_some() {
        app.poll_import(&ctx);
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(10));
    }
    app.open_paper(&app.papers[0].clone()).unwrap();
    let page = loop {
        let output = frame(&mut app, &ctx, vec![]);
        if let Some(rect) = output.shapes.iter().find_map(|s| match &s.shape {
            egui::Shape::Mesh(m) if m.calc_bounds().height() > 600. => Some(m.calc_bounds()),
            _ => None,
        }) {
            break rect;
        }
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(10));
    };
    for (button, kind, y) in [
        ("Highlight", "highlight", 72.),
        ("Underline", "underline", 134.),
        ("Strike", "strikeout", 156.),
        ("Area", "area", 216.),
    ] {
        click_named(&mut app, &ctx, button);
        let start = page.left_top() + egui::vec2(61., y);
        let end = start + egui::vec2(120., if kind == "area" { 60. } else { 1. });
        let _ = frame(&mut app, &ctx, pointer(start, true));
        let _ = frame(&mut app, &ctx, vec![egui::Event::PointerMoved(end)]);
        let _ = frame(&mut app, &ctx, pointer(end, false));
        assert!(
            app.reader
                .as_ref()
                .unwrap()
                .annotations
                .iter()
                .any(|a| a.kind == kind),
            "{kind}"
        );
    }
    click_named(&mut app, &ctx, "Note");
    let point = page.left_top() + egui::vec2(225., 330.);
    frame(&mut app, &ctx, pointer(point, true));
    frame(&mut app, &ctx, pointer(point, false));
    app.reader.as_mut().unwrap().view.note_draft = "draft".into();
    click_named(&mut app, &ctx, "Save");
    let reader = app.reader.as_ref().unwrap();
    assert_eq!(reader.annotations.len(), 5);
    let mut note = reader
        .annotations
        .iter()
        .find(|a| a.kind == "note")
        .unwrap()
        .clone();
    assert_eq!(note.comment, "draft");
    note.comment = "revised".into();
    note.version += 1;
    app.reader_actions(crate::reader::ReaderAction {
        new_annotation: Some(note),
        close_reader: true,
        ..Default::default()
    })
    .unwrap();
    drop(app);
    let mut app = profile.open();
    app.open_paper(&app.papers[0].clone()).unwrap();
    let marks = &app.reader.as_ref().unwrap().annotations;
    assert_eq!(marks.len(), 5);
    assert!(marks
        .iter()
        .any(|a| a.kind == "note" && a.comment == "revised" && a.version == 2));
}

#[test]
fn batch_enrich_scopes_and_legacy_summary_migration() {
    let profile = TestProfile::create();
    let mut app = profile.open();
    app.db
        .execute(
            "INSERT INTO papers(id, title, authors, year, journal, doi, abstract_text, notes)
             VALUES (1, 'Complete Paper Title', 'Alice; Bob', '2025', 'CVPR', '10.1000/test', 'Long abstract text here.', 'my note\n\n【AI 论文总结】\n## 1. Summary'),
                    (2, 'orcid_button-web', '', '2025', '', '', '', '')",
            [],
        )
        .unwrap();
    app.new_collection = "Vision".into();
    app.add_collection().unwrap();
    let cid = app.collections[0].id;
    app.db
        .execute(
            "INSERT INTO paper_collections(paper_id, collection_id) VALUES (2, ?1)",
            [cid],
        )
        .unwrap();
    drop(app);

    // Reopen triggers legacy AI summary migration automatically
    let mut app = profile.open();
    assert!(app.ai.summary_paper_ids.contains(&1));
    assert_eq!(
        app.read_paper_summary(1).as_deref(),
        Some("【AI 论文总结】\n## 1. Summary")
    );
    assert_eq!(
        app.papers.iter().find(|p| p.id == 1).unwrap().notes,
        "my note"
    );

    // Default skip_complete = true skips paper 1 (complete) and keeps paper 2 (incomplete)
    assert!(app.batch_enrich_skip_complete);
    let all_pending = app.papers_for_batch_enrich(&BatchEnrichScope::All);
    assert_eq!(all_pending.len(), 1);
    assert_eq!(all_pending[0].id, 2);

    // Disabling skip_complete returns both papers in All scope
    app.batch_enrich_skip_complete = false;
    assert_eq!(app.papers_for_batch_enrich(&BatchEnrichScope::All).len(), 2);
    let col_papers = app.papers_for_batch_enrich(&BatchEnrichScope::Collection(cid));
    assert_eq!(col_papers.len(), 1);
    assert_eq!(col_papers[0].id, 2);
}
