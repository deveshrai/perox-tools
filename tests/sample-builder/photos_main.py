"""Photo Organizer: the main window, made in the designer."""
from builder import Form, W, q, Rust

INK = "#111827"
MUTED = "#6b7280"
LINE = "#e5e7eb"
ACCENT = "#2563eb"
BG = "#ffffff"
C = "root.compact"

ROWS = ('[{ header: true, title: "December 2026", note: "6 photos" }, '
        '{ photos: [{ id: 1, favorite: true }, { id: 2 }, { id: 3 }, { id: 4 }, { id: 5 }] }, '
        '{ header: true, title: "November 2026", note: "3 photos" }, { photos: [{ id: 6 }, { id: 7 }, { id: 8 }] }]')


def button(id, text, on, primary=False, icon=None, danger=False, dark=False, **props):
    p = dict(text=text, **props)
    for flag, name in [(primary, "primary"), (danger, "danger"), (dark, "dark")]:
        if flag:
            p[name] = "true"
    if icon:
        p["icon"] = icon
    return W("ActionButton", id, on={"clicked": on}, **p)


def panel(id, *children, **props):
    p = dict(background="#ffffff", border_radius="14px", border_width="1px", border_color=LINE)
    p.update(props)
    return W("Rectangle", id, **p)[W("VerticalLayout", padding="18px", spacing="12px", alignment="start")[children]]


def heading(text, note):
    return W("VerticalLayout", spacing="2px", horizontal_stretch="1")[
        W("Text", text=text, font_size=f"{C} ? 22px : 26px", font_weight="700", color=INK, overflow="elide"),
        W("Text", text=note, font_size="13px", color=MUTED, overflow="elide"),
    ]


def build_main(ide, path):
    ui = Form(ide, path)
    ui.clear(props=())
    icons = {n: ui.icon(n) for n in [
        "images", "book-image", "copy", "settings", "heart", "rotate-cw", "info", "folder-open", "trash-2",
        "x", "chevron-left", "chevron-right", "plus", "check", "square-check", "external-link", "arrow-left",
        "folder-plus", "refresh-cw", "sparkles", "download", "search-check"]}
    I = lambda n: icons[n]

    props = [
        ("compact", "bool", "self.width < 760px", "out"),
        # The window's size, for laying out the grid in Rust.
        ("win_w", "length", "self.width", "out"),
        ("win_h", "length", "self.height", "out"),
        ("page", "int", "0", "in-out"),
        ("toast", "string", q(""), "in-out"),
        # The grid
        ("rows", "[Row]", ROWS, "in"),
        ("thumb_size", "length", "160px", "in"),
        ("scroll_y", "length", "0px", "in-out"),
        ("lib_title", "string", q("Library"), "in"),
        ("lib_note", "string", q("1,284 photos · 2019–2026"), "in"),
        ("scoped", "bool", "false", "in"),
        ("busy_note", "string", q(""), "in"),
        ("picking", "bool", "false", "in-out"),
        ("picked_note", "string", q("Pick photos"), "in"),
        ("picked_count", "int", "0", "in"),
        # Albums
        ("albums", "[AlbumItem]", '[{ id: 1, name: "Favourites", count: "24 photos", special: true }, { id: 2, name: "Summer in Lisbon", count: "86 photos" }, { id: 3, name: "Kitchen renovation", count: "41 photos" }]', "in"),
        ("albums_note", "string", q("2 albums and your favourites"), "in"),
        # The viewer
        ("viewer", "bool", "false", "in-out"),
        ("v_image", "image", None, "in"),
        ("v_title", "string", q("IMG_2041.jpg"), "in"),
        ("v_sub", "string", q("Saturday, June 4, 2024 · 18:22"), "in"),
        ("v_place", "string", q("12 of 1,284"), "in"),
        ("v_favorite", "bool", "false", "in"),
        ("v_info", "[Info]", '[{ label: "Camera", value: "Fujifilm X-T5" }, { label: "Exposure", value: "1/250 s · f/2.8 · ISO 200 · 33 mm" }, { label: "Size", value: "6240 × 4160 · 8.1 MB" }]', "in"),
        ("v_has_place", "bool", "true", "in"),
        ("info_open", "bool", "true", "in-out"),
        # On a phone the details are a sheet over the photo, shut at first.
        ("info_sheet", "bool", "false", "in-out"),
        # Album sheet
        ("album_sheet", "bool", "false", "in-out"),
        ("album_names", "[string]", '["Summer in Lisbon", "Kitchen renovation"]', "in"),
        ("album_pick", "int", "0", "in-out"),
        ("new_album", "string", q(""), "in-out"),
        # Duplicates
        ("dups", "[Dup]", "[]", "in"),
        ("dups_note", "string", q("Look for photos that are in the library more than once."), "in"),
        ("dups_busy", "bool", "false", "in"),
        # Settings
        ("folders", "[string]", '["~/Pictures"]', "in"),
        ("folders_note", "string", q("1,284 photos in 1 folder"), "in"),
        ("cache_note", "string", q("Thumbnails: 84 MB"), "in"),
        ("delete_armed", "bool", "false", "in-out"),
    ]
    for name, ty, default, vis in props:
        ui.prop(name, ty, default, vis)

    for name, params in [
        ("page_changed", [("index", "int")]), ("photo_clicked", [("id", "int")]), ("close_viewer", []),
        ("next_photo", []), ("prev_photo", []), ("toggle_favorite", []), ("rotate", []), ("reveal", []),
        ("open_external", []), ("open_map", []), ("delete_photo", []), ("add_to_album", []), ("album_chosen", []),
        ("create_album", []), ("album_clicked", [("id", "int")]), ("clear_scope", []), ("start_picking", []),
        ("stop_picking", []), ("picked_to_album", []), ("picked_delete", []), ("remove_from_album", []),
        ("find_duplicates", []), ("dup_toggled", [("id", "int")]), ("delete_duplicates", []), ("add_folder", []),
        ("remove_folder", [("index", "int")]), ("import_folder", []), ("rescan", []), ("clear_cache", []),
        ("load_sample", []), ("tick", []),
    ]:
        ui.callback(name, params)

    ui.root(title=q("Photo Organizer"), preferred_width="1280px", preferred_height="820px", min_width="360px",
            min_height="560px", background=BG, icon='@image-url("images/app-icon.svg")')
    ui.add("#", W("Timer", "ticker", interval="120ms", running="true", on={"triggered": Rust("tick")}))
    ui.add("#", W("Timer", "toast_timer", interval="3s", running='root.toast != ""', on={"triggered": 'root.toast = "";'}))

    ui.add("#", W("AdaptiveNav"))
    ui.x("designer.remove_widget", widget="home")
    ui.x("designer.remove_widget", widget="settings")
    for k, v in dict(
        title=q("Photos"), subtitle="root.lib_note", logo='@image-url("images/app-icon.svg")',
        pages='["Library", "Albums", "Duplicates", "Settings"]',
        icons=f'[{I("images")}, {I("book-image")}, {I("copy")}, {I("settings")}]',
        current="<=> root.page", sidebar_background="#f9fafb", sidebar_foreground="#374151",
        selected_background="#e0e7ff", selected_foreground="#1e3a8a", accent=ACCENT, sidebar_width="210px",
        content_background=BG,
    ).items():
        ui.set("nav", k, v)
    ui.handler("nav", "page-changed(index)", Rust("page_changed"))

    pad = f"{C} ? 12px : 24px"
    library = W("VerticalLayout", "library", header="if nav.current == 0", padding=pad, padding_bottom="0px",
                spacing="10px")[
        W("HorizontalLayout", spacing="8px")[
            button("scope_back", q(""), Rust("clear_scope"), icon=I("arrow-left"), header="if root.scoped",
                   y="(parent.height - self.height) / 2"),
            heading("root.lib_title", 'root.busy_note != "" ? root.busy_note : root.picking ? root.picked_note : root.lib_note'),
            W("HorizontalLayout", header="if !root.picking", spacing="8px")[
                button("pick_btn", 'root.compact ? "" : "Select"', Rust("start_picking"), icon=I("square-check"),
                       y="(parent.height - self.height) / 2"),
                button("import_btn", 'root.compact ? "" : "Import"', Rust("import_folder"), primary=True,
                       icon=I("download"), y="(parent.height - self.height) / 2", header="if !root.scoped"),
            ],
            W("HorizontalLayout", header="if root.picking", spacing="8px")[
                button("pick_album", 'root.compact ? "" : "Add to album"', Rust("picked_to_album"), icon=I("plus"),
                       enabled="root.picked_count > 0", y="(parent.height - self.height) / 2"),
                button("pick_remove", 'root.compact ? "" : "Take out"', Rust("remove_from_album"), icon=I("x"),
                       enabled="root.picked_count > 0", header="if root.scoped", y="(parent.height - self.height) / 2"),
                button("pick_delete", 'root.delete_armed ? "Press again" : root.compact ? "" : "Delete"',
                       Rust("picked_delete"), danger=True, icon=I("trash-2"), enabled="root.picked_count > 0",
                       y="(parent.height - self.height) / 2"),
                button("pick_done", q("Done"), Rust("stop_picking"), primary=True, y="(parent.height - self.height) / 2"),
            ],
        ],
        W("ListView", "grid", vertical_stretch="1", content_y="<=> root.scroll_y")[
            W("GridRow", header="for r in root.rows", data="r", size="root.thumb_size", picking="root.picking",
              on={"clicked(id)": Rust("photo_clicked")}),
        ],
        W("VerticalLayout", header="if root.rows.length == 0", alignment="center", spacing="12px", vertical_stretch="1")[
            W("Text", text='root.scoped ? "Nothing here yet: add photos from the library (Select, then Add to album)." : "No photos yet. Add a folder of photos, or try the sample ones."',
              font_size="14px", color=MUTED, horizontal_alignment="center", wrap="word-wrap"),
            W("HorizontalLayout", header="if !root.scoped", alignment="center", spacing="8px")[
                button("empty_add", q("Add a folder"), Rust("add_folder"), primary=True, icon=I("folder-plus")),
                button("empty_sample", q("Sample photos"), Rust("load_sample"), icon=I("sparkles")),
            ],
        ],
    ]

    albums = W("ScrollView", "albums_scroll", header="if nav.current == 1")[
        W("VerticalLayout", width="albums_scroll.visible-width", padding=pad, spacing="18px", alignment="start")[
            W("HorizontalLayout")[heading(q("Albums"), "root.albums_note")],
            W("FlexboxLayout", "album_grid", spacing="18px")[
                W("AlbumTile", header="for a in root.albums", album="a",
                  width=f"{C} ? (album_grid.width - 18px) / 2 : 190px", on={"clicked(id)": Rust("album_clicked")}),
            ],
        ],
    ]

    dups = W("VerticalLayout", "dups_page", header="if nav.current == 2", padding=pad, spacing="14px")[
        W("HorizontalLayout", spacing="8px")[
            heading(q("Duplicates"), "root.dups_note"),
            button("dup_find", 'root.dups_busy ? "Looking…" : "Look for copies"', Rust("find_duplicates"),
                   icon=I("search-check"), enabled="!root.dups_busy", y="(parent.height - self.height) / 2"),
        ],
        W("Rectangle", background="#ffffff", border_radius="12px", border_width="1px", border_color=LINE,
          vertical_stretch="1")[
            W("ListView")[W("DupRow", header="for d in root.dups", dup="d", on={"toggled(id)": Rust("dup_toggled")})],
        ],
        W("HorizontalLayout", header="if root.dups.length > 0", alignment="end")[
            button("dup_delete", q("Move the unticked to the trash"), Rust("delete_duplicates"), danger=True,
                   icon=I("trash-2")),
        ],
    ]

    settings = W("ScrollView", "set_scroll", header="if nav.current == 3")[
        W("VerticalLayout", width="set_scroll.visible-width", padding=pad, spacing="16px", alignment="start")[
            W("HorizontalLayout")[heading(q("Settings"), "root.folders_note")],
            panel("folders_card",
                  W("Text", text=q("Your photo folders"), font_size="15px", font_weight="700", color=INK),
                  W("Text", text=q("The library shows every photo in these folders and the folders inside them: JPEG, PNG, WebP, GIF, TIFF, BMP. Nothing is moved or changed; albums and favourites are kept by the app."),
                    font_size="13px", color=MUTED, wrap="word-wrap"),
                  W("VerticalLayout", spacing="6px")[
                      W("HorizontalLayout", header="for f[i] in root.folders", spacing="8px")[
                          W("Text", text="f", font_size="13px", color=INK, vertical_alignment="center",
                            horizontal_stretch="1", overflow="elide"),
                          button(None, q(""), "root.remove-folder(i);", icon=I("x")),
                      ],
                  ],
                  W("FlexboxLayout", spacing="8px")[
                      button("add_folder_btn", q("Add a folder"), Rust("add_folder"), icon=I("folder-plus")),
                      button("rescan_btn", q("Look again"), Rust("rescan"), icon=I("refresh-cw")),
                      button("import_btn2", q("Import from a card or folder"), Rust("import_folder"), icon=I("download")),
                  ]),
            panel("cache_card",
                  W("Text", text=q("Thumbnails"), font_size="15px", font_weight="700", color=INK),
                  W("Text", text="root.cache_note", font_size="13px", color=MUTED),
                  W("FlexboxLayout", spacing="8px")[
                      button("cache_btn", q("Clear them"), Rust("clear_cache"), icon=I("trash-2")),
                      button("sample_btn", q("Add sample photos"), Rust("load_sample"), icon=I("sparkles")),
                  ]),
        ],
    ]
    for pg in [library, albums, dups, settings]:
        ui.add("nav", pg)

    # The viewer: the photo over everything, its details beside it; keys move through.
    viewer = W("Rectangle", "viewer_box", header="if root.viewer", background="#000000")[
        W("FocusScope", "keys", width="parent.width", height="parent.height",
          on={"key-pressed(event)": "if event.text == Key.LeftArrow { root.prev-photo(); return accept; } if event.text == Key.RightArrow { root.next-photo(); return accept; } if event.text == Key.Escape { root.close-viewer(); return accept; } if event.text == \"f\" { root.toggle-favorite(); return accept; } if event.text == \"i\" { if root.compact { root.info-sheet = !root.info-sheet; } else { root.info-open = !root.info-open; } return accept; } return reject;",
              "init": "self.focus();"})[
            W("HorizontalLayout", x="0", y="0", width="parent.width", height="parent.height")[
                W("VerticalLayout", horizontal_stretch="1")[
                    W("HorizontalLayout", padding="10px", padding_top="10px + root.safe-area-insets.top", spacing="8px",
                      height="56px + root.safe-area-insets.top")[
                        button("v_close", q(""), Rust("close_viewer"), icon=I("x"), dark=True),
                        W("VerticalLayout", alignment="center", horizontal_stretch="1")[
                            W("Text", text="root.v_title", font_size="14px", font_weight="600", color="#ffffff", overflow="elide"),
                            W("Text", text="root.v_sub", font_size="11px", color="#9ca3af", overflow="elide"),
                        ],
                        button("v_fav", q(""), Rust("toggle_favorite"), icon=I("heart"), dark=True,
                               background="root.v_favorite ? #f43f5e : #ffffff1a"),
                        button("v_rotate", q(""), Rust("rotate"), icon=I("rotate-cw"), dark=True),
                        button("v_album", q(""), Rust("add_to_album"), icon=I("plus"), dark=True),
                        button("v_info", q(""), "if root.compact { root.info-sheet = !root.info-sheet; } else { root.info-open = !root.info-open; }", icon=I("info"), dark=True),
                        button("v_delete", q(""), Rust("delete_photo"), icon=I("trash-2"), dark=True),
                    ],
                    W("Rectangle", vertical_stretch="1")[
                        W("Image", source="root.v_image", width="parent.width", height="parent.height", image_fit="contain"),
                        W("TouchArea", width="parent.width / 3", x="0", on={"clicked": Rust("prev_photo")}),
                        W("TouchArea", width="parent.width / 3", x="parent.width * 2 / 3", on={"clicked": Rust("next_photo")}),
                        W("Rectangle", header=f"if !{C}", x="12px", y="(parent.height - self.height) / 2", width="40px",
                          height="40px", border_radius="20px", background="#ffffff1a")[
                            W("Image", source=I("chevron-left"), colorize="#ffffff", width="22px", height="22px",
                              x="(parent.width - self.width) / 2", y="(parent.height - self.height) / 2"),
                        ],
                        W("Rectangle", header=f"if !{C}", x="parent.width - 52px", y="(parent.height - self.height) / 2",
                          width="40px", height="40px", border_radius="20px", background="#ffffff1a")[
                            W("Image", source=I("chevron-right"), colorize="#ffffff", width="22px", height="22px",
                              x="(parent.width - self.width) / 2", y="(parent.height - self.height) / 2"),
                        ],
                        W("Rectangle", "info_sheet_box", header=f"if root.info_sheet && {C}", x="0",
                          width="parent.width", height="min(self.preferred-height, parent.height * 0.7)",
                          y="parent.height - self.height", background="#111111f0", border_radius="16px")[
                            W("TouchArea"),
                            W("VerticalLayout", padding="18px", spacing="12px", alignment="start")[
                                W("HorizontalLayout")[
                                    W("Text", text=q("Details"), font_size="15px", font_weight="700", color="#ffffff",
                                      horizontal_stretch="1", vertical_alignment="center"),
                                    button("v_sheet_close", q(""), "root.info-sheet = false;", icon=I("x"), dark=True),
                                ],
                                W("InfoRow", header="for i in root.v_info", info="i"),
                                W("FlexboxLayout", spacing="8px")[
                                    button("v_map2", q("Map"), Rust("open_map"), icon=I("external-link"), dark=True,
                                           header="if root.v_has_place"),
                                    button("v_open2", q("Open in another app"), Rust("open_external"),
                                           icon=I("external-link"), dark=True),
                                ],
                            ],
                        ],
                    ],
                    W("Text", text="root.v_place", font_size="11px", color="#9ca3af", horizontal_alignment="center",
                      height="28px + root.safe-area-insets.bottom", vertical_alignment="center"),
                ],
                W("Rectangle", header=f"if root.info_open && !{C}", width="300px", background="#111111")[
                    W("VerticalLayout", padding="20px", spacing="14px", alignment="start")[
                        W("Text", text=q("Details"), font_size="15px", font_weight="700", color="#ffffff"),
                        W("InfoRow", header="for i in root.v_info", info="i"),
                        W("HorizontalLayout", spacing="8px", alignment="start")[
                            button("v_map", q("Map"), Rust("open_map"), icon=I("external-link"), dark=True,
                                   header="if root.v_has_place"),
                            button("v_reveal", q("Show in folder"), Rust("reveal"), icon=I("folder-open"), dark=True),
                        ],
                        button("v_open", q("Open in another app"), Rust("open_external"), icon=I("external-link"), dark=True),
                    ],
                ],
            ],
        ],
    ]
    ui.add("#", viewer)

    sheet = W("Rectangle", "album_scrim", header="if root.album_sheet", background="#11182766")[
        W("TouchArea", on={"clicked": "root.album-sheet = false;"}),
        W("Rectangle", width=f"min(parent.width - 24px, 400px)", height="self.preferred-height",
          x="(parent.width - self.width) / 2", y="(parent.height - self.height) / 2", background="#ffffff",
          border_radius="16px")[
            W("TouchArea"),
            W("VerticalLayout", padding="20px", spacing="12px")[
                W("Text", text=q("Add to an album"), font_size="18px", font_weight="700", color=INK),
                W("ComboBox", header="if root.album_names.length > 0", model="root.album_names",
                  current_index="<=> root.album_pick"),
                button("album_ok", q("Add"), Rust("album_chosen"), primary=True, header="if root.album_names.length > 0"),
                W("Rectangle", height="1px", background=LINE),
                W("Text", text=q("Or a new album"), font_size="12px", font_weight="600", color=MUTED),
                W("HorizontalLayout", spacing="8px")[
                    W("LineEdit", text="<=> root.new_album", placeholder_text=q("Name"), horizontal_stretch="1",
                      on={"accepted(text)": Rust("create_album")}),
                    button("album_new", q("Make it"), Rust("create_album"), icon=I("plus")),
                ],
            ],
        ],
    ]
    ui.add("#", sheet)

    ui.add("#", W("Rectangle", "toast_box", header='if root.toast != ""', background=INK, border_radius="10px",
                  width="min(self.preferred-width, parent.width - 32px)", height="44px",
                  x="(parent.width - self.width) / 2",
                  y=f"parent.height - self.height - ({C} ? 80px : 24px) - root.safe-area-insets.bottom")[
        W("HorizontalLayout", padding_left="16px", padding_right="16px")[
            W("Text", text="root.toast", color="#ffffff", font_size="13px", vertical_alignment="center", overflow="elide"),
        ],
    ])
    ui.save()
    return ui
