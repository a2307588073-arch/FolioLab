use super::*;

fn sample_paper(id: i64, title: &str, authors: &str, year: &str) -> Paper {
    Paper {
        id,
        title: title.to_owned(),
        authors: authors.to_owned(),
        year: year.to_owned(),
        journal: "IEEE Trans.".to_owned(),
        volume: "12".to_owned(),
        issue: "3".to_owned(),
        pages: "10-20".to_owned(),
        doi: format!("10.1000/p{id}"),
        tags: "research".to_owned(),
        ..Paper::default()
    }
}

#[test]
fn reuses_numbers_merges_groups_and_avoids_duplicate_bibliography() {
    let p1 = sample_paper(1, "First Paper", "Zhang, Mei", "2025");
    let p2 = sample_paper(2, "Second Paper", "Li, Wei", "2024");
    let p3 = sample_paper(3, "Third Paper", "Wang, Lin", "2023");

    // Scenario 1: First insert paper 1 -> [1]
    let plan1 = plan_citations(
        &HashMap::new(),
        std::slice::from_ref(&p1),
        CitationStyle::GbT7714,
    );
    assert_eq!(plan1.in_text, "[1]");
    assert_eq!(plan1.newly_added.len(), 1);
    assert_eq!(plan1.newly_added[0].1, 1);

    // Scenario 2: Second insert paper 1 and paper 2 -> [1, 2], only paper 2 is newly added!
    let plan2 = plan_citations(
        &plan1.updated_registry,
        &[p1.clone(), p2.clone()],
        CitationStyle::GbT7714,
    );
    assert_eq!(plan2.in_text, "[1, 2]");
    assert_eq!(plan2.newly_added.len(), 1);
    assert_eq!(plan2.newly_added[0].0.id, 2);
    assert_eq!(plan2.newly_added[0].1, 2);

    // Scenario 3: Re-insert already cited paper 2 -> [2], 0 new bibliography entries!
    let plan3 = plan_citations(
        &plan2.updated_registry,
        std::slice::from_ref(&p2),
        CitationStyle::GbT7714,
    );
    assert_eq!(plan3.in_text, "[2]");
    assert!(plan3.newly_added.is_empty());

    // Scenario 4: Insert brand-new paper 3 -> [3], 1 new bibliography entry!
    let plan4 = plan_citations(
        &plan3.updated_registry,
        std::slice::from_ref(&p3),
        CitationStyle::GbT7714,
    );
    assert_eq!(plan4.in_text, "[3]");
    assert_eq!(plan4.newly_added.len(), 1);
    assert_eq!(plan4.newly_added[0].1, 3);

    // Scenario 5: Superscript vs non-superscript HTML generation
    assert_eq!(citation_paste_html("[1]", false), "<span>[1]</span>");
    assert_eq!(citation_paste_html("[1, 2]", true), "<sup>[1, 2]</sup>");
}

#[test]
fn generates_endnote_enw_xml_and_temp_citation() {
    let paper = sample_paper(
        7,
        "A Lightweight Event-Detection Framework",
        "Zhang, Mei; Li, Wei",
        "2025",
    );
    assert_eq!(endnote_temp_citation(&paper), "{Zhang, 2025 #7}");
    let enw = endnote_enw_for(&paper);
    assert!(enw.contains("%T A Lightweight Event-Detection Framework"));
    let parsed = parse_endnote_or_ris(&enw, "enw");
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0].title, paper.title);

    let xml = endnote_xml_for_papers(std::slice::from_ref(&paper));
    let parsed_xml = parse_endnote_or_ris(&xml, "xml");
    assert_eq!(parsed_xml.len(), 1);
    assert_eq!(parsed_xml[0].year, "2025");

    let sources = word_sources_xml(&[paper]);
    assert!(sources.contains("<b:Tag>Zhang2025_7</b:Tag>"));
}

#[test]
fn wordcraft_end_to_end_scenarios_1_to_5_and_invalid_path() {
    let p1 = sample_paper(1, "First Paper", "Zhang, Mei", "2025");
    let p2 = sample_paper(2, "Second Paper", "Li, Wei", "2024");
    let p3 = sample_paper(3, "Third Paper", "Wang, Lin", "2023");

    let requested = std::env::var("LPV_TEST_WORDCRAFT_DIR").ok();
    let wordcraft_dir = requested.as_deref().unwrap_or(DEFAULT_WORDCRAFT_DIR);
    // Scenario 8: Invalid target folder path returns a clear error
    let bad_opts = WordCraftOptions {
        style: CitationStyle::GbT7714,
        placement: WordCraftPlacement::BeforeBibliography,
        marker: String::new(),
        superscript: false,
        include_bibliography: true,
        bib_title: "参考文献".to_owned(),
        open_if_not_running: false,
    };
    let err = insert_into_wordcraft(
        wordcraft_dir,
        Path::new(r"Z:\nonexistent_folder_xyz\bad.docx"),
        std::slice::from_ref(&p1),
        &HashMap::new(),
        &bad_opts,
    )
    .unwrap_err();
    assert!(err.contains("不存在"));

    let cli = wordcraft_cli_path(wordcraft_dir);
    if !cli.is_file() {
        assert!(
            requested.is_none(),
            "WordCraft CLI missing at {}",
            cli.display()
        );
        eprintln!("WordCraft CLI unavailable. Invalid-path test ran, skipping live insertions.");
        return;
    }
    let docx = std::env::temp_dir().join(format!("lpv-citation-{}.docx", uuid::Uuid::new_v4()));

    // 1) First insert Paper 1 (non-superscript) -> [1]
    let r1 = insert_into_wordcraft(
        wordcraft_dir,
        &docx,
        std::slice::from_ref(&p1),
        &HashMap::new(),
        &bad_opts,
    )
    .unwrap();
    assert_eq!(r1.citation_text, "[1]");

    // 2) Second insert Paper 1 + Paper 2 (non-superscript) -> [1, 2]
    let r2 = insert_into_wordcraft(
        wordcraft_dir,
        &docx,
        &[p1.clone(), p2.clone()],
        &r1.updated_registry,
        &bad_opts,
    )
    .unwrap();
    assert_eq!(r2.citation_text, "[1, 2]");

    // 3) Third insert already cited Paper 2 (superscript ON) -> [2]
    let sup_opts = WordCraftOptions {
        superscript: true,
        ..bad_opts.clone()
    };
    let r3 = insert_into_wordcraft(
        wordcraft_dir,
        &docx,
        std::slice::from_ref(&p2),
        &r2.updated_registry,
        &sup_opts,
    )
    .unwrap();
    assert_eq!(r3.citation_text, "[2]");

    // 4) Fourth insert brand-new Paper 3 (superscript ON) -> [3]
    let r4 = insert_into_wordcraft(
        wordcraft_dir,
        &docx,
        std::slice::from_ref(&p3),
        &r3.updated_registry,
        &sup_opts,
    )
    .unwrap();
    assert_eq!(r4.citation_text, "[3]");

    // Verify final document text: single bibliography, no duplicates, all citations intact
    let out = silent_command(&cli)
        .arg("text")
        .arg(&docx)
        .output()
        .unwrap();
    assert!(out.status.success());
    let txt = String::from_utf8_lossy(&out.stdout);
    assert_eq!(
        txt.matches("参考文献").count(),
        1,
        "bib heading duplicated: {txt}"
    );
    assert!(txt.contains("[1]"), "missing [1] in: {txt}");
    assert!(txt.contains("[1, 2]"), "missing [1, 2] in: {txt}");
    assert!(txt.contains("[2]"), "missing [2] in: {txt}");
    assert!(txt.contains("[3]"), "missing [3] in: {txt}");
    assert_eq!(
        txt.matches("First Paper").count(),
        1,
        "dup First Paper: {txt}"
    );
    assert_eq!(
        txt.matches("Second Paper").count(),
        1,
        "dup Second Paper: {txt}"
    );
    assert_eq!(
        txt.matches("Third Paper").count(),
        1,
        "dup Third Paper: {txt}"
    );

    let _ = fs::remove_file(&docx);
}

#[test]
fn endnote_roundtrip_preserves_unicode_and_multiple_authors() {
    let p = sample_paper(42, "图像传感器 & readout", "Zhang, Mei; 林知远", "2026");
    for (ext, content) in [
        ("enw", endnote_enw_for(&p)),
        ("xml", endnote_xml_for_papers(std::slice::from_ref(&p))),
    ] {
        let back = parse_endnote_or_ris(&content, ext);
        assert_eq!(back.len(), 1);
        assert_eq!(back[0].title, p.title, "{ext}");
        assert_eq!(back[0].authors, p.authors, "{ext}");
        assert_eq!(back[0].doi, p.doi, "{ext}");
        assert_eq!(back[0].journal, p.journal, "{ext}");
    }
}
