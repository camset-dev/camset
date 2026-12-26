use super::*;

#[cfg(test)]
mod sdk_setup_tests {
    use super::*;

    #[test]
    fn embedded_probe_sources_cover_all_local_includes() {
        assert_eq!(EMBEDDED_PROBE_SOURCES.len(), 14);
        for (rel, content) in EMBEDDED_PROBE_SOURCES {
            assert!(!content.trim().is_empty(), "{rel} embedded empty");
        }
        let cpp = EMBEDDED_PROBE_SOURCES.iter().find(|(r, _)| *r == "probe/camset_probe.cpp").unwrap().1;
        let common_names: Vec<&str> = EMBEDDED_PROBE_SOURCES
            .iter()
            .filter_map(|(r, _)| r.strip_prefix("common/"))
            .collect();
        for inc in ["camera_net.h", "sdk_session.h", "sdk_connect.h", "callback_wait.h", "ftp_server_json.h", "never_touch.h", "remote.h", "sdk_values.h", "settings_file.h"] {
            assert!(cpp.contains(&format!("\"{inc}\"")), "expected include {inc}");
            assert!(common_names.contains(&inc), "missing embedded header {inc}");
        }
        assert!(common_names.contains(&"sha256.h"), "missing transitive header sha256.h");
        assert!(common_names.contains(&"sdk_program.cmake"), "missing sdk_program.cmake");
        assert!(common_names.contains(&"macos_deploy.cmake"), "missing macos_deploy.cmake");
    }

    #[test]
    fn archive_entry_safety_rejects_zip_slip() {
        for ok in ["SimpleCli.zip", "CrSDK_v2/SimpleCli.zip", "app/CRSDK/CameraRemote_SDK.h", "external/crsdk/libCr_Core.dylib"] {
            assert!(!is_unsafe_archive_entry(ok), "expected safe: {ok}");
        }
        for bad in ["", "/etc/passwd", r"\Windows\System32\x", r"C:\evil.txt", "../outside", "a/../../outside", "a/..\\b", "nul\0byte", "ctrl\x07byte"] {
            assert!(is_unsafe_archive_entry(bad), "expected unsafe: {bad}");
        }
    }

    #[test]
    fn classify_archive_entries_distinguishes_outer_inner_and_api_ref() {
        assert_eq!(
            classify_archive_entries(&["readme.txt".into(), "SimpleCli.zip".into(), "CrSDK_API_Reference_v2.02.00.zip".into()]),
            ArchiveKind::OuterWithSimpleCli("SimpleCli.zip".into())
        );
        assert_eq!(
            classify_archive_entries(&["CrSDK_v2/SimpleCli.zip".into()]),
            ArchiveKind::OuterWithSimpleCli("CrSDK_v2/SimpleCli.zip".into())
        );
        assert_eq!(
            classify_archive_entries(&["app/CRSDK/CameraRemote_SDK.h".into(), "external/crsdk/libCr_Core.dylib".into()]),
            ArchiveKind::DirectSimpleCli
        );
        assert_eq!(
            classify_archive_entries(&["SimpleCli/app/CRSDK/CameraRemote_SDK.h".into(), "SimpleCli/external/crsdk/Cr_Core.dll".into()]),
            ArchiveKind::DirectSimpleCli
        );
        assert_eq!(
            classify_archive_entries(&["html/".into(), "html/index.html".into(), "html/release_notes/2_02_00.html".into()]),
            ArchiveKind::ApiReferenceOnly
        );
        assert_eq!(classify_archive_entries(&["random/file.txt".into()]), ArchiveKind::Unknown);
    }

    #[test]
    fn cmake_version_parser_checks_minimums() {
        assert_eq!(parse_cmake_version("cmake version 4.5.1\n\nCMake suite..."), Some((4, 5)));
        assert_eq!(parse_cmake_version("cmake version 3.16.3\r\n"), Some((3, 16)));
        assert_eq!(parse_cmake_version("cmake version 3.28.0-rc1\n"), Some((3, 28)));
        assert_eq!(parse_cmake_version("not cmake"), None);
    }

    #[test]
    fn detect_sdk_os_identifies_mac_win_and_linux_elf() {
        let dir = std::env::temp_dir().join(format!("camset_sdk_detect_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);

        let mac = dir.join("mac");
        std::fs::create_dir_all(&mac).unwrap();
        std::fs::write(mac.join("libCr_Core.dylib"), b"").unwrap();
        assert_eq!(detect_crsdk_os(&mac), Some("Mac"));

        let win = dir.join("win");
        std::fs::create_dir_all(&win).unwrap();
        std::fs::write(win.join("Cr_Core.dll"), b"").unwrap();
        assert_eq!(detect_crsdk_os(&win), Some("Win64"));

        let x64 = dir.join("lx64");
        std::fs::create_dir_all(&x64).unwrap();
        let mut elf = [0u8; 20];
        elf[..4].copy_from_slice(b"\x7fELF");
        elf[18..20].copy_from_slice(&62u16.to_le_bytes());
        std::fs::write(x64.join("libCr_Core.so"), elf).unwrap();
        assert_eq!(detect_crsdk_os(&x64), Some("Linux64PC"));

        let arm = dir.join("larm");
        std::fs::create_dir_all(&arm).unwrap();
        elf[18..20].copy_from_slice(&183u16.to_le_bytes());
        std::fs::write(arm.join("libCr_Core.so"), elf).unwrap();
        assert_eq!(detect_crsdk_os(&arm), Some("Linux64ARMv8"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn augmented_path_includes_platform_tool_dirs() {
        let dirs = augmented_path_dirs(Some(OsStr::new(if cfg!(windows) { r"C:\Custom\Bin" } else { "/custom/bin" })));
        assert!(dirs.contains(&PathBuf::from(if cfg!(windows) { r"C:\Custom\Bin" } else { "/custom/bin" })));
        if cfg!(target_os = "macos") {
            assert!(dirs.contains(&PathBuf::from("/opt/homebrew/bin")));
            assert!(dirs.contains(&PathBuf::from("/Applications/CMake.app/Contents/bin")));
        } else if cfg!(windows) {
            assert!(dirs.iter().any(|p| p.to_string_lossy().contains("CMake")));
        } else {
            assert!(dirs.contains(&PathBuf::from("/usr/bin")));
        }
    }

    #[test]
    fn managed_probe_candidates_match_config_dir_layout() {
        let base = Path::new("/tmp/cfg_camset_editor");
        let list = managed_probe_candidates(base);
        let exe = probe_exe_filename();
        assert!(list.iter().any(|p| *p == base.join("camera_link").join("probe").join("build").join(&exe)));
        if cfg!(windows) {
            assert_eq!(list[0], base.join("camera_link").join("probe").join("build").join("Release").join(&exe));
        }
    }

    #[test]
    fn managed_probe_outdated_detects_changed_embedded_sources() {
        let dir = std::env::temp_dir().join(format!("camset_probe_outdated_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let base = managed_camera_link_dir(&dir);
        let probe_bin = base.join("probe").join("build").join(probe_exe_filename());

        // No built managed binary yet -> not flagged as outdated.
        assert!(!managed_probe_outdated(&dir));

        std::fs::create_dir_all(probe_bin.parent().unwrap()).unwrap();
        std::fs::write(&probe_bin, b"stub").unwrap();
        write_embedded_sources(&base).unwrap();
        assert!(!managed_probe_outdated(&dir));

        // Both LF and CRLF line endings match embedded content regardless of host checkout line endings.
        let probe_cpp = base.join("probe").join("camset_probe.cpp");
        let orig = std::fs::read_to_string(&probe_cpp).unwrap();
        let lf = orig.replace("\r\n", "\n");
        let crlf = lf.replace('\n', "\r\n");
        std::fs::write(&probe_cpp, &lf).unwrap();
        assert!(!managed_probe_outdated(&dir));
        std::fs::write(&probe_cpp, &crlf).unwrap();
        assert!(!managed_probe_outdated(&dir));

        // Modified or missing embedded source marks the managed build outdated.
        std::fs::write(&probe_cpp, format!("{orig}\n// stale change\n")).unwrap();
        assert!(managed_probe_outdated(&dir));

        write_embedded_sources(&base).unwrap();
        assert!(!managed_probe_outdated(&dir));
        std::fs::remove_file(base.join("common").join("sdk_session.h")).unwrap();
        assert!(managed_probe_outdated(&dir));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn stage_and_validate_sdk_folder_rejects_missing_and_escaping_symlinks() {
        let dir = std::env::temp_dir().join(format!("camset_sdk_stage_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let bad_dir = dir.join("empty_folder");
        std::fs::create_dir_all(&bad_dir).unwrap();
        assert!(locate_simplecli_root(&bad_dir).is_none());

        let fake_sdk = dir.join("fake_sdk");
        std::fs::create_dir_all(fake_sdk.join("app").join("CRSDK")).unwrap();
        std::fs::create_dir_all(fake_sdk.join("external").join("crsdk").join("CrAdapter")).unwrap();
        std::fs::write(fake_sdk.join("app").join("CRSDK").join("CameraRemote_SDK.h"), b"").unwrap();
        std::fs::write(fake_sdk.join("app").join("CrDebugString.cpp"), b"").unwrap();

        let wrong_os = if host_sdk_os() == Some("Mac") { "Cr_Core.dll" } else { "libCr_Core.dylib" };
        std::fs::write(fake_sdk.join("external").join("crsdk").join(wrong_os), b"").unwrap();
        let err = validate_simplecli(&fake_sdk).unwrap_err();
        assert!(err.contains("download for"), "{err}");

        #[cfg(unix)]
        {
            let sym_root = dir.join("sym_test");
            std::fs::create_dir_all(&sym_root).unwrap();
            std::fs::write(sym_root.join("real.so"), b"ok").unwrap();
            std::os::unix::fs::symlink("real.so", sym_root.join("good_link.so")).unwrap();
            assert!(validate_safe_tree(&sym_root).is_ok());

            std::os::unix::fs::symlink("../etc/passwd", sym_root.join("bad_link")).unwrap();
            let link_err = validate_safe_tree(&sym_root).unwrap_err();
            assert!(link_err.contains("unsafe symbolic link"), "{link_err}");
        }

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sdk_setup_window_opens_from_connect_and_closes_on_escape() {
        use eframe::App as _;
        use egui::accesskit::{Action as Ak, ActionRequest, NodeId};
        let mut app = App::new(vec![], Prefs::default());
        app.link_ui.show_connect = true;

        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let mut frame = eframe::Frame::_new_kittest();
        let mut run = |app: &mut App, events: Vec<egui::Event>| {
            let out = ctx.run(egui::RawInput { events, ..Default::default() }, |ctx| app.update(ctx, &mut frame));
            out.platform_output.accesskit_update
                .map(|t| t.nodes.iter().filter_map(|(id, n)| n.label().or(n.value()).map(|l| (*id, n.role(), l.to_string()))).collect::<Vec<_>>())
                .unwrap_or_default()
        };
        let click = |target: NodeId| vec![egui::Event::AccessKitActionRequest(ActionRequest { action: Ak::Click, target, data: None })];
        let esc = || vec![egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }];

        let _ = run(&mut app, vec![]);
        let said = run(&mut app, vec![]);
        let setup_btn = said
            .iter()
            .find(|(_, r, l)| *r == egui::accesskit::Role::Button && l.contains("Set up from Sony SDK"))
            .expect("Set up from Sony SDK button in Connect window")
            .0;

        let _ = run(&mut app, click(setup_btn));
        assert!(app.link_ui.show_sdk_setup, "clicking button opens SDK setup window");

        let said = run(&mut app, vec![]);
        assert!(said.iter().any(|(_, r, l)| *r == egui::accesskit::Role::Button && l == "Select Sony SDK zip & build…"), "{said:?}");
        assert!(said.iter().any(|(_, r, l)| *r == egui::accesskit::Role::Button && l == "Select unpacked SDK folder & build…"), "{said:?}");

        let _ = run(&mut app, esc());
        assert!(!app.link_ui.show_sdk_setup, "Escape closes SDK setup window");
    }

    #[test]
    fn connect_window_starts_compact_and_resizes_cleanly() {
        use eframe::App as _;
        let mut prefs = Prefs { link: "network".into(), ..Default::default() };
        // Even if an older version saved a huge "connect" width, the redesigned picker starts compact.
        prefs.sub_windows.insert("connect".into(), [40.0, 40.0, 1100.0, 620.0]);
        prefs.cameras.push(KnownCamera {
            name: "My a1 II with a very long camera nickname".into(),
            model: "ILCE-1M2".into(),
            link: "network".into(),
            ip: "192.0.2.50".into(),
            ..Default::default()
        });
        let mut app = App::new(vec![], prefs);
        app.link_ui.net_health = Some(NetHealth {
            ip: "192.0.2.50".into(),
            grade: NetGrade::Unreachable,
            sent: 3,
            received: 0,
            avg_ms: None,
            ptp_open: false,
            summary: "Camera did not answer at 192.0.2.50 — check Wi-Fi/LAN power and remote shooting settings on the body".into(),
            detail: String::new(),
        });
        app.link_ui.show_connect = true;

        let ctx = egui::Context::default();
        let mut frame = eframe::Frame::_new_kittest();
        let screen = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1600.0, 1000.0));
        let mut settle = |app: &mut App| {
            for _ in 0..4 {
                let _ = ctx.run(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ctx| {
                    app.update(ctx, &mut frame);
                });
            }
            app.prefs.sub_windows.get("connect_picker").copied().expect("connect_picker rect recorded")
        };

        let closed_rect = settle(&mut app);
        assert!(closed_rect[2] <= 480.0, "Connect window started too wide: {closed_rect:?}");

        // Expanding the bottom manual-connection caret automatically grows window height without blowing up width.
        app.link_ui.connect_manual_open = Some(true);
        let manual_rect = settle(&mut app);
        assert!(manual_rect[2] <= 480.0, "Expanding manual connection widened window: {manual_rect:?}");
        assert!(manual_rect[3] > closed_rect[3] + 40.0, "Window height did not grow with manual caret: closed={closed_rect:?} manual={manual_rect:?}");

        // Collapsing it again shrinks the window height back down cleanly.
        app.link_ui.connect_manual_open = Some(false);
        let back_rect = settle(&mut app);
        assert!((back_rect[3] - closed_rect[3]).abs() <= 8.0, "Window height did not shrink back: closed={closed_rect:?} back={back_rect:?}");
    }

    #[test]
    fn connect_buttons_depress_and_fire_on_single_click_without_row_overlay_theft() {
        use eframe::App as _;
        let dir = std::env::temp_dir().join(format!("camset_conn_btn_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let fake_probe = dir.join("fake_probe_stub");
        std::fs::write(&fake_probe, b"stub").unwrap();

        let make_app = || {
            let mut prefs = Prefs {
                link: "usb".into(),
                probe_path: Some(fake_probe.to_string_lossy().into_owned()),
                ..Default::default()
            };
            prefs.cameras.push(KnownCamera {
                name: "Studio a1 II".into(),
                model: "ILCE-1M2".into(),
                link: "network".into(),
                ip: "192.0.2.50".into(),
                ..Default::default()
            });
            let mut app = App::new(vec![], prefs);
            app.link_ui.discovered.push(Discovered {
                model: "ILCE-7M5".into(),
                connection: "USB".into(),
                id: "9999999".into(),
                ..Default::default()
            });
            app.link_ui.show_connect = true;
            app
        };

        let screen = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1280.0, 900.0));
        let find_connect_buttons = |tree: &egui::accesskit::TreeUpdate| -> Vec<egui::Rect> {
            let mut rects: Vec<egui::Rect> = tree
                .nodes
                .iter()
                .filter(|(_, n)| n.role() == egui::accesskit::Role::Button && n.label() == Some("Connect"))
                .filter_map(|(_, n)| {
                    let b = n.bounds()?;
                    Some(egui::Rect::from_min_max(
                        egui::pos2(b.x0 as f32, b.y0 as f32),
                        egui::pos2(b.x1 as f32, b.y1 as f32),
                    ))
                })
                .collect();
            rects.sort_by(|a, b| a.min.y.partial_cmp(&b.min.y).unwrap());
            rects
        };
        let button_painted_rect = |shapes: &[egui::epaint::ClippedShape], target: egui::Pos2| -> Option<(egui::Rect, egui::Stroke)> {
            let mut best: Option<(f32, egui::Rect, egui::Stroke)> = None;
            fn visit(shapes: &[egui::epaint::Shape], target: egui::Pos2, best: &mut Option<(f32, egui::Rect, egui::Stroke)>) {
                for s in shapes {
                    match s {
                        egui::epaint::Shape::Rect(r) if r.rect.expand(4.0).contains(target) && r.rect.width() < 140.0 && r.rect.height() < 48.0 => {
                            let area = r.rect.width() * r.rect.height();
                            if best.is_none_or(|(b_area, _, _)| area < b_area) {
                                *best = Some((area, r.rect, r.stroke));
                            }
                        }
                        egui::epaint::Shape::Vec(v) => visit(v, target, best),
                        _ => {}
                    }
                }
            }
            for cs in shapes {
                visit(std::slice::from_ref(&cs.shape), target, &mut best);
            }
            best.map(|(_, rect, stroke)| (rect, stroke))
        };

        // 1. Saved (KnownCamera) row: single-click on left label does not connect, pointer-down on
        //    "Connect" visibly depresses the button (not stolen by conn_known_dbl), and releasing
        //    completes connection on a SINGLE click.
        {
            let mut app = make_app();
            let ctx = egui::Context::default();
            ctx.enable_accesskit();
            let mut frame = eframe::Frame::_new_kittest();
            let mut t = 1.0_f64;
            let mut step = |app: &mut App, events: Vec<egui::Event>| -> egui::FullOutput {
                t += 0.05;
                ctx.run(
                    egui::RawInput { screen_rect: Some(screen), time: Some(t), events, ..Default::default() },
                    |ctx| app.update(ctx, &mut frame),
                )
            };

            let _ = step(&mut app, vec![]);
            let out = step(&mut app, vec![]);
            let btns = find_connect_buttons(out.platform_output.accesskit_update.as_ref().expect("accesskit tree"));
            assert_eq!(btns.len(), 2, "expected Connect buttons for known + found rows: {btns:?}");
            let known_btn = btns[0].center();

            // Single-click on the row's left info area (left of the Connect button) must NOT trigger connect.
            let info_pos = egui::pos2(btns[0].min.x - 80.0, known_btn.y);
            let _ = step(&mut app, vec![
                egui::Event::PointerMoved(info_pos),
                egui::Event::PointerButton { pos: info_pos, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE },
            ]);
            let _ = step(&mut app, vec![
                egui::Event::PointerMoved(info_pos),
                egui::Event::PointerButton { pos: info_pos, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE },
            ]);
            assert!(app.link_ui.show_connect, "single click on row text must not trigger connect");
            assert!(app.link_ui.camera_job.is_none());

            // Hover over "Connect", then press primary mouse button down: button must receive active press
            // and visibly shrink inward (`active.expansion < hovered.expansion`).
            let hover_out = step(&mut app, vec![egui::Event::PointerMoved(known_btn)]);
            let (hover_rect, _) = button_painted_rect(&hover_out.shapes, known_btn).expect("hovered Connect button rect");

            let down_out = step(&mut app, vec![
                egui::Event::PointerMoved(known_btn),
                egui::Event::PointerButton { pos: known_btn, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE },
            ]);
            let (active_rect, active_stroke) = button_painted_rect(&down_out.shapes, known_btn).expect("active Connect button rect");
            assert!(
                active_rect.width() < hover_rect.width() && active_rect.height() < hover_rect.height(),
                "Connect button did not visibly depress on mouse-down (overlay stole press?): hover={hover_rect:?} active={active_rect:?}"
            );
            assert_eq!(
                active_stroke.color,
                ctx.style().visuals.widgets.active.bg_stroke.color,
                "Connect button did not enter active widget visual state on mouse-down"
            );

            // Release mouse button (a single click): Connect dialog closes immediately and Read job starts.
            let _ = step(&mut app, vec![
                egui::Event::PointerMoved(known_btn),
                egui::Event::PointerButton { pos: known_btn, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE },
            ]);
            assert!(!app.link_ui.show_connect, "single click on Connect must close dialog immediately");
            assert_eq!(app.prefs.link, "network");
            assert_eq!(app.prefs.camera_ip, "192.0.2.50");
            assert!(
                app.link_ui.camera_job.as_ref().is_some_and(|j| j.kind == JobKind::Read),
                "single click on known Connect must start JobKind::Read immediately"
            );
        }

        // 2. Unmatched discovered row: single click on its "Connect" button also fires immediately,
        //    and double-clicking the left info area still works as a shortcut.
        {
            let mut app = make_app();
            let ctx = egui::Context::default();
            ctx.enable_accesskit();
            let mut frame = eframe::Frame::_new_kittest();
            let mut t = 10.0_f64;
            let mut step = |app: &mut App, events: Vec<egui::Event>| -> egui::FullOutput {
                t += 0.05;
                ctx.run(
                    egui::RawInput { screen_rect: Some(screen), time: Some(t), events, ..Default::default() },
                    |ctx| app.update(ctx, &mut frame),
                )
            };

            let _ = step(&mut app, vec![]);
            let out = step(&mut app, vec![]);
            let btns = find_connect_buttons(out.platform_output.accesskit_update.as_ref().expect("accesskit tree"));
            let found_btn = btns[1].center();

            let _ = step(&mut app, vec![
                egui::Event::PointerMoved(found_btn),
                egui::Event::PointerButton { pos: found_btn, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE },
            ]);
            let _ = step(&mut app, vec![
                egui::Event::PointerMoved(found_btn),
                egui::Event::PointerButton { pos: found_btn, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE },
            ]);
            assert!(!app.link_ui.show_connect, "single click on discovered Connect must close dialog immediately");
            assert_eq!(app.prefs.link, "usb");
            assert!(
                app.link_ui.camera_job.as_ref().is_some_and(|j| j.kind == JobKind::Read),
                "single click on discovered Connect must start JobKind::Read immediately"
            );
        }

        // 3. Double-clicking a row's left info area still triggers connect cleanly.
        {
            let mut app = make_app();
            let ctx = egui::Context::default();
            ctx.enable_accesskit();
            let mut frame = eframe::Frame::_new_kittest();
            let mut t = 20.0_f64;
            let mut step = |app: &mut App, events: Vec<egui::Event>| -> egui::FullOutput {
                t += 0.04;
                ctx.run(
                    egui::RawInput { screen_rect: Some(screen), time: Some(t), events, ..Default::default() },
                    |ctx| app.update(ctx, &mut frame),
                )
            };

            let _ = step(&mut app, vec![]);
            let out = step(&mut app, vec![]);
            let btns = find_connect_buttons(out.platform_output.accesskit_update.as_ref().expect("accesskit tree"));
            let info_pos = egui::pos2(btns[0].min.x - 80.0, btns[0].center().y);
            for pressed in [true, false, true, false] {
                let _ = step(&mut app, vec![
                    egui::Event::PointerMoved(info_pos),
                    egui::Event::PointerButton { pos: info_pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE },
                ]);
            }
            assert!(!app.link_ui.show_connect, "double-clicking left camera info area should still connect");
            assert!(app.link_ui.camera_job.as_ref().is_some_and(|j| j.kind == JobKind::Read));
        }

        let _ = std::fs::remove_dir_all(&dir);
    }

    fn build_test_zip(entries: &[(&str, &[u8], u32, Option<&str>)]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut cd = Vec::new();
        for &(name, body, ext_attr, sym_target) in entries {
            let payload = sym_target.map(|t| t.as_bytes()).unwrap_or(body);
            let lfh_off = out.len() as u32;
            let nb = name.as_bytes();
            out.extend_from_slice(b"PK\x03\x04");
            out.extend_from_slice(&20u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&[0u8; 8]);
            out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
            out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
            out.extend_from_slice(&(nb.len() as u16).to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(nb);
            out.extend_from_slice(payload);

            cd.extend_from_slice(b"PK\x01\x02");
            cd.extend_from_slice(&((3u16 << 8) | 20u16).to_le_bytes());
            cd.extend_from_slice(&20u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&[0u8; 8]);
            cd.extend_from_slice(&(payload.len() as u32).to_le_bytes());
            cd.extend_from_slice(&(payload.len() as u32).to_le_bytes());
            cd.extend_from_slice(&(nb.len() as u16).to_le_bytes());
            cd.extend_from_slice(&[0u8; 6]);
            cd.extend_from_slice(&[0u8; 2]);
            cd.extend_from_slice(&ext_attr.to_le_bytes());
            cd.extend_from_slice(&lfh_off.to_le_bytes());
            cd.extend_from_slice(nb);
        }
        let cd_off = out.len() as u32;
        let cd_sz = cd.len() as u32;
        out.extend_from_slice(&cd);
        out.extend_from_slice(b"PK\x05\x06");
        out.extend_from_slice(&[0u8; 4]);
        let cnt = entries.len() as u16;
        out.extend_from_slice(&cnt.to_le_bytes());
        out.extend_from_slice(&cnt.to_le_bytes());
        out.extend_from_slice(&cd_sz.to_le_bytes());
        out.extend_from_slice(&cd_off.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out
    }

    #[test]
    fn zip_preflight_blocks_disguises_symlinks_lfh_mismatch_and_bombs_while_allowing_sibling_links() {
        let dir = std::env::temp_dir().join(format!("camset_zip_preflight_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        // 1. Disguised non-ZIP payload
        let tar_disguised = dir.join("fake.zip");
        std::fs::write(&tar_disguised, [0u8; 64]).unwrap();
        assert!(inspect_zip_archive(&tar_disguised, 1 << 20, 100, 1 << 20).unwrap_err().contains("not a ZIP"));

        // 2. Escaping symlink
        let esc = dir.join("esc.zip");
        std::fs::write(&esc, build_test_zip(&[("app/bad", b"", 0o120777 << 16, Some("../etc/passwd"))])).unwrap();
        let err_esc = inspect_zip_archive(&esc, 1 << 20, 100, 1 << 20).unwrap_err();
        assert!(err_esc.contains("unsafe symbolic link"), "{err_esc}");

        // 3. Symlink directory prefix poisoning
        let dir_sym = dir.join("dir_sym.zip");
        std::fs::write(
            &dir_sym,
            build_test_zip(&[
                ("sub", b"", 0o120777 << 16, Some("target")),
                ("sub/payload.txt", b"hi", 0o100644 << 16, None),
            ]),
        )
        .unwrap();
        let err_sym = inspect_zip_archive(&dir_sym, 1 << 20, 100, 1 << 20).unwrap_err();
        assert!(err_sym.contains("through symlink directory"), "{err_sym}");

        // 4. LFH vs CD name mismatch
        let mut raw = build_test_zip(&[("good.txt", b"hello", 0o100644 << 16, None)]);
        raw[30..38].copy_from_slice(b"evil.txt");
        let mismatch = dir.join("mismatch.zip");
        std::fs::write(&mismatch, raw).unwrap();
        let err_mis = inspect_zip_archive(&mismatch, 1 << 20, 100, 1 << 20).unwrap_err();
        assert!(err_mis.contains("filename mismatch"), "{err_mis}");

        // 5. Decompressed size budget exceeded
        let bomb = dir.join("bomb.zip");
        std::fs::write(&bomb, build_test_zip(&[("big.bin", &[b'a'; 128], 0o100644 << 16, None)])).unwrap();
        assert!(inspect_zip_archive(&bomb, 1 << 20, 100, 64).unwrap_err().contains("uncompressed size"));

        // 6. Valid sibling shared-library symlink passes
        let good = dir.join("good.zip");
        std::fs::write(
            &good,
            build_test_zip(&[
                ("lib/libCr_Core.so.2.0", b"elf", 0o100755 << 16, None),
                ("lib/libCr_Core.so", b"", 0o120777 << 16, Some("libCr_Core.so.2.0")),
            ]),
        )
        .unwrap();
        let names = inspect_zip_archive(&good, 1 << 20, 100, 1 << 20).expect("sibling symlink allowed");
        assert_eq!(names, vec!["lib/libCr_Core.so.2.0", "lib/libCr_Core.so"]);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn macho_cputypes_folder_priority_and_root_symlink_rejection() {
        let dir = std::env::temp_dir().join(format!("camset_sdk_wave2_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let single = dir.join("arm64.dylib");
        let mut h = [0u8; 16];
        h[0..4].copy_from_slice(&0xfeed_facfu32.to_le_bytes());
        h[4..8].copy_from_slice(&0x0100_000cu32.to_le_bytes());
        std::fs::write(&single, h).unwrap();
        assert_eq!(macho_cputypes(&single), Some(vec![0x0100_000c]));

        let fat = dir.join("universal.dylib");
        let mut fh = vec![0u8; 64];
        fh[0..4].copy_from_slice(&0xcafe_babeu32.to_be_bytes());
        fh[4..8].copy_from_slice(&2u32.to_be_bytes());
        fh[8..12].copy_from_slice(&0x0100_0007u32.to_be_bytes());
        fh[28..32].copy_from_slice(&0x0100_000cu32.to_be_bytes());
        std::fs::write(&fat, fh).unwrap();
        assert_eq!(macho_cputypes(&fat), Some(vec![0x0100_0007, 0x0100_000c]));

        let bad = dir.join("tiny");
        std::fs::write(&bad, b"abc").unwrap();
        assert_eq!(macho_cputypes(&bad), None);

        let arc_dir = dir.join("folder");
        std::fs::create_dir_all(&arc_dir).unwrap();
        std::fs::write(arc_dir.join("aaa_other.zip"), b"PK\x05\x06").unwrap();
        std::fs::write(arc_dir.join("CrSDK_API_Reference_v2.00.zip"), b"PK\x05\x06").unwrap();
        let expected_sdk = arc_dir.join("CrSDK_v2.00_Mac.ZIP");
        std::fs::write(&expected_sdk, b"PK\x05\x06").unwrap();
        assert_eq!(find_folder_archive(&arc_dir), Some(expected_sdk));

        #[cfg(unix)]
        {
            let target = dir.join("real_sdk");
            std::fs::create_dir_all(target.join("app").join("CRSDK")).unwrap();
            std::fs::create_dir_all(target.join("external").join("crsdk")).unwrap();
            std::fs::write(target.join("app").join("CRSDK").join("CameraRemote_SDK.h"), b"").unwrap();
            let sym = dir.join("linked_sdk");
            std::os::unix::fs::symlink(&target, &sym).unwrap();
            assert!(validate_safe_tree(&sym).is_err());
            assert!(locate_simplecli_root(&sym).is_none());
        }

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "requires local Sony SDK under ../kit/sdk and build tools; run explicitly with --ignored"]
    fn local_end_to_end_build_with_sdk_if_present() {
        let sdk_simple = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("kit").join("sdk").join("SimpleCli");
        assert!(sdk_simple.is_dir(), "expected local kit/sdk/SimpleCli at {}", sdk_simple.display());
        let dir = std::env::temp_dir().join(format!("camset_e2e_sdk_build_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let prog = Arc::new(Mutex::new(SdkBuildProgress {
            stage: "Starting…".into(),
            log: String::new(),
            started: Instant::now(),
            cancel: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            done: None,
        }));
        let out = run_sdk_build_sync(&dir, SdkSource::Folder(sdk_simple), &prog);
        let log = prog.lock().unwrap().log.clone();
        match out {
            SdkBuildOutcome::Ok { probe_path, .. } => assert!(probe_path.is_file(), "{log}"),
            SdkBuildOutcome::Err(e) => panic!("end-to-end build failed: {e}\n--- log ---\n{log}"),
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn vs_cmake_generator_mapping_parses_major_versions() {
        assert_eq!(parse_vs_cmake_generator("17.12.34001\r\n"), Some("Visual Studio 17 2022"));
        assert_eq!(parse_vs_cmake_generator("18.0.1"), Some("Visual Studio 18 2026"));
        assert_eq!(parse_vs_cmake_generator("16.11.2"), Some("Visual Studio 16 2019"));
        assert_eq!(parse_vs_cmake_generator(""), None);
        assert_eq!(parse_vs_cmake_generator("unknown"), None);
    }

    #[test]
    fn poll_sdk_setup_updates_prefs_and_status_on_completion() {
        let dir = std::env::temp_dir().join(format!("camset_poll_sdk_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let fake_probe = dir.join(probe_exe_filename());
        std::fs::write(&fake_probe, b"probe").unwrap();

        let mut app = App::new(vec![], Prefs::default());
        app.link_ui.sdk_setup.building = Some(Arc::new(Mutex::new(SdkBuildProgress {
            stage: "Verifying…".into(),
            log: "fake build log\n".into(),
            started: Instant::now(),
            cancel: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            done: Some(SdkBuildOutcome::Ok {
                probe_path: fake_probe.clone(),
                note: Some("note".into()),
            }),
        })));
        app.poll_sdk_setup();

        assert!(app.link_ui.sdk_setup.building.is_none());
        assert_eq!(app.link_ui.sdk_setup.last_log, "fake build log\n");
        assert_eq!(app.prefs.probe_path.as_deref(), Some(fake_probe.to_string_lossy().as_ref()));
        assert!(app.status.starts_with("Camera link ready:"), "{}", app.status);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn run_sdk_build_pipeline_with_fake_cmake_builds_and_verifies() {
        use std::os::unix::fs::PermissionsExt;

        let dir = std::env::temp_dir().join(format!("camset_fake_sdk_pipeline_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let bin_dir = dir.join("bin");
        let cfg_dir = dir.join("config");
        let sdk_src = dir.join("sdk_src").join("SimpleCli");
        let crsdk = sdk_src.join("external").join("crsdk");
        std::fs::create_dir_all(&bin_dir).unwrap();
        std::fs::create_dir_all(&cfg_dir).unwrap();
        std::fs::create_dir_all(sdk_src.join("app").join("CRSDK")).unwrap();
        std::fs::create_dir_all(crsdk.join("CrAdapter")).unwrap();
        std::fs::write(sdk_src.join("app").join("CRSDK").join("CameraRemote_SDK.h"), b"// header\n").unwrap();
        std::fs::write(sdk_src.join("app").join("CrDebugString.cpp"), b"// debug\n").unwrap();
        if let Some(cr_core) = cr_core_name_for(host_sdk_os().unwrap()) {
            let p = crsdk.join(cr_core);
            if cfg!(target_os = "linux") {
                let mut elf = [0u8; 20];
                elf[..4].copy_from_slice(b"\x7fELF");
                let mach: u16 = if std::env::consts::ARCH == "aarch64" { 183 } else { 62 };
                elf[18..20].copy_from_slice(&mach.to_le_bytes());
                std::fs::write(&p, elf).unwrap();
                std::fs::write(crsdk.join("libxml2.so.2"), b"stub").unwrap();
            } else {
                std::fs::write(&p, b"").unwrap();
            }
        }

        let cr_core_name = cr_core_name_for(host_sdk_os().unwrap()).unwrap();
        let fake_cmake = bin_dir.join("cmake");
        let script = format!(
            r#"#!/bin/sh
set -eu
PATH="/usr/bin:/bin:${{PATH:-}}"
export PATH
if [ "${{1:-}}" = "--version" ]; then
  echo "cmake version 3.28.1"
  exit 0
fi
if [ "${{1:-}}" = "-S" ]; then
  src="$2"
  build="$4"
  test -f "$src/CMakeLists.txt"
  test -f "$src/camset_probe.cpp"
  test -f "$src/../common/ftp_server_json.h"
  mkdir -p "$build"
  printf 'CMAKE_HOME_DIRECTORY:INTERNAL=%s\n' "$src" > "$build/CMakeCache.txt"
  exit 0
fi
if [ "${{1:-}}" = "--build" ]; then
  build="$2"
  mkdir -p "$build"
  : > "$build/{cr_core_name}"
  cat > "$build/camset_probe" <<'PROBE'
#!/bin/sh
echo "usage: camset_probe ..." >&2
exit 2
PROBE
  chmod 755 "$build/camset_probe"
  exit 0
fi
exit 1
"#
        );
        std::fs::write(&fake_cmake, script).unwrap();
        std::fs::set_permissions(&fake_cmake, std::fs::Permissions::from_mode(0o755)).unwrap();

        let prog = Arc::new(Mutex::new(SdkBuildProgress {
            stage: "Starting…".into(),
            log: String::new(),
            started: Instant::now(),
            cancel: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            done: None,
        }));
        let dirs = vec![bin_dir];
        let path_env = std::env::join_paths(&dirs).unwrap();
        let out = run_sdk_build_sync_with_tools(&cfg_dir, SdkSource::Folder(sdk_src), &prog, &dirs, &path_env);
        let log = prog.lock().unwrap().log.clone();
        match out {
            SdkBuildOutcome::Ok { probe_path, .. } => {
                assert!(probe_path.is_file(), "missing fake probe at {}: {log}", probe_path.display());
                assert!(managed_sdk_ready(&cfg_dir));
            }
            SdkBuildOutcome::Err(e) => panic!("fake SDK pipeline failed: {e}\n--- log ---\n{log}"),
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sha256_hex_file_matches_nist_and_multi_block_vectors() {
        let dir = std::env::temp_dir().join(format!("camset_sdk_sha256_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let empty = dir.join("empty.bin");
        std::fs::write(&empty, b"").unwrap();
        assert_eq!(
            sha256_hex_file(&empty).unwrap(),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );

        let abc = dir.join("abc.bin");
        std::fs::write(&abc, b"abc").unwrap();
        assert_eq!(
            sha256_hex_file(&abc).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );

        let large = dir.join("large.bin");
        let bytes = vec![b'a'; 10_000];
        std::fs::write(&large, &bytes).unwrap();
        let expected: String = camset_editor::ftpset::sha256(&bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(sha256_hex_file(&large).unwrap(), expected);

        assert!(sha256_hex_file(&dir.join("missing.bin")).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ldconfig_has_libxml2_matches_arch_and_rejects_mismatches() {
        let out_x64 = "\tlibxml2.so.2 (libc6,x86-64) => /lib/x86_64-linux-gnu/libxml2.so.2\n";
        let out_arm = "\tlibxml2.so.2 (libc6,AArch64) => /lib/aarch64-linux-gnu/libxml2.so.2\n";
        let out_i386 = "\tlibxml2.so.2 (libc6) => /lib/i386-linux-gnu/libxml2.so.2\n";
        let out_other = "\tlibxml2.so.99 (libc6,x86-64) => /lib/x86_64-linux-gnu/libxml2.so.99\n";

        assert!(ldconfig_has_libxml2(out_x64, "x86_64"));
        assert!(!ldconfig_has_libxml2(out_x64, "aarch64"));
        assert!(ldconfig_has_libxml2(out_arm, "aarch64"));
        assert!(!ldconfig_has_libxml2(out_arm, "x86_64"));
        assert!(!ldconfig_has_libxml2(out_i386, "x86_64"));
        assert!(!ldconfig_has_libxml2(out_other, "x86_64"));
        assert!(ldconfig_has_libxml2(out_i386, "riscv64"));
    }

    #[test]
    fn detect_crsdk_os_and_validate_simplecli_reject_wrong_os_and_arch() {
        let dir = std::env::temp_dir().join(format!("camset_sdk_arch_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let elf_hdr = |machine: u16| -> [u8; 20] {
            let mut buf = [0u8; 20];
            buf[..4].copy_from_slice(b"\x7fELF");
            buf[18..20].copy_from_slice(&machine.to_le_bytes());
            buf
        };

        let elf_x64 = dir.join("elf_x64");
        std::fs::write(&elf_x64, "").unwrap();
        let cr_elf_x64 = dir.join("crsdk_elf_x64");
        std::fs::create_dir_all(&cr_elf_x64).unwrap();
        std::fs::write(cr_elf_x64.join("libCr_Core.so"), elf_hdr(62)).unwrap();
        assert_eq!(detect_crsdk_os(&cr_elf_x64), Some("Linux64PC"));

        let cr_elf_arm = dir.join("crsdk_elf_arm");
        std::fs::create_dir_all(&cr_elf_arm).unwrap();
        std::fs::write(cr_elf_arm.join("libCr_Core.so"), elf_hdr(183)).unwrap();
        assert_eq!(detect_crsdk_os(&cr_elf_arm), Some("Linux64ARMv8"));

        let cr_elf_bad = dir.join("crsdk_elf_bad");
        std::fs::create_dir_all(&cr_elf_bad).unwrap();
        std::fs::write(cr_elf_bad.join("libCr_Core.so"), elf_hdr(999)).unwrap();
        assert_eq!(detect_crsdk_os(&cr_elf_bad), None);

        let cr_win = dir.join("crsdk_win");
        std::fs::create_dir_all(&cr_win).unwrap();
        std::fs::write(cr_win.join("Cr_Core.dll"), b"").unwrap();
        assert_eq!(detect_crsdk_os(&cr_win), Some("Win64"));

        let mk_simplecli = |name: &str| {
            let root = dir.join(name);
            std::fs::create_dir_all(root.join("app").join("CRSDK")).unwrap();
            std::fs::create_dir_all(root.join("external").join("crsdk").join("CrAdapter")).unwrap();
            std::fs::write(root.join("app").join("CRSDK").join("CameraRemote_SDK.h"), b"").unwrap();
            std::fs::write(root.join("app").join("CrDebugString.cpp"), b"").unwrap();
            root
        };

        // Wrong-OS rejection on current host.
        if let Some(want_os) = host_sdk_os() {
            let wrong = mk_simplecli("wrong_os");
            if want_os == "Win64" {
                std::fs::write(wrong.join("external").join("crsdk").join("libCr_Core.so"), elf_hdr(62)).unwrap();
                let err = validate_simplecli(&wrong).unwrap_err();
                assert!(err.contains("Linux64PC") && err.contains("Win64"), "{err}");
            } else {
                std::fs::write(wrong.join("external").join("crsdk").join("Cr_Core.dll"), b"").unwrap();
                let err = validate_simplecli(&wrong).unwrap_err();
                assert!(err.contains("Win64") && err.contains(want_os), "{err}");
            }

            // Wrong-arch rejection on macOS (Mach-O slice) and Linux (ELF machine).
            #[cfg(target_os = "macos")]
            {
                let wrong_arch = mk_simplecli("wrong_mac_arch");
                let other_cpu: u32 = if std::env::consts::ARCH == "aarch64" { 0x0100_0007 } else { 0x0100_000c };
                let mut mh = [0u8; 16];
                mh[0..4].copy_from_slice(&0xfeed_facfu32.to_le_bytes());
                mh[4..8].copy_from_slice(&other_cpu.to_le_bytes());
                std::fs::write(wrong_arch.join("external").join("crsdk").join("libCr_Core.dylib"), mh).unwrap();
                let err = validate_simplecli(&wrong_arch).unwrap_err();
                assert!(err.contains("architecture slice") && err.contains(std::env::consts::ARCH), "{err}");
            }
            #[cfg(target_os = "linux")]
            {
                let wrong_arch = mk_simplecli("wrong_linux_arch");
                let other_machine: u16 = if want_os == "Linux64PC" { 183 } else { 62 };
                std::fs::write(
                    wrong_arch.join("external").join("crsdk").join("libCr_Core.so"),
                    elf_hdr(other_machine),
                )
                .unwrap();
                let err = validate_simplecli(&wrong_arch).unwrap_err();
                assert!(err.contains(want_os), "{err}");
            }
        }

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn remove_dir_all_force_and_pre_cancelled_helper_behave_safely() {
        let dir = std::env::temp_dir().join(format!("camset_sdk_clean_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let ro_tree = dir.join("readonly_tree");
        let nested = ro_tree.join("sub");
        std::fs::create_dir_all(&nested).unwrap();
        let locked_file = nested.join("locked.txt");
        std::fs::write(&locked_file, b"ro").unwrap();
        let mut perms = std::fs::metadata(&locked_file).unwrap().permissions();
        perms.set_readonly(true);
        std::fs::set_permissions(&locked_file, perms).unwrap();

        remove_dir_all_force(&ro_tree).unwrap();
        assert!(!ro_tree.exists());
        // Removing an already-absent path is a clean no-op.
        remove_dir_all_force(&ro_tree).unwrap();

        #[cfg(unix)]
        {
            let cancel = std::sync::atomic::AtomicBool::new(true);
            let mut cmd = std::process::Command::new("/bin/sh");
            cmd.args(["-c", "sleep 20"]);
            let t0 = Instant::now();
            let (code, out) = run_helper_cancellable(&mut cmd, None, Duration::from_secs(20), Some(&cancel)).unwrap();
            assert_eq!(code, None);
            assert!(out.contains(HELPER_CANCELLED), "{out}");
            assert!(t0.elapsed() < Duration::from_secs(4), "took {:?}", t0.elapsed());
        }

        let _ = std::fs::remove_dir_all(&dir);
    }
}
