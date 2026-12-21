"""GPS Track Explorer: the main window, made in the designer."""
from builder import Form, W, q, Rust

INK = "#111827"
MUTED = "#6b7280"
LINE = "#e5e7eb"
ACCENT = "#0d9488"
BG = "#f8fafc"
C = "root.compact"
MID = "(parent.height - self.height) / 2"


def button(id, text, on, primary=False, icon=None, danger=False, **props):
    p = dict(text=text, **props)
    for flag, name in [(primary, "primary"), (danger, "danger")]:
        if flag:
            p[name] = "true"
    if icon:
        p["icon"] = icon
    return W("ActionButton", id, on={"clicked": on}, **p)


def heading(text, note):
    return W("VerticalLayout", spacing="2px", horizontal_stretch="1")[
        W("Text", text=text, font_size=f"{C} ? 22px : 26px", font_weight="700", color=INK, overflow="elide"),
        W("Text", text=note, font_size="13px", color=MUTED, overflow="elide"),
    ]


def card(id, *children, **props):
    p = dict(background="#ffffff", border_radius="14px", border_width="1px", border_color=LINE)
    p.update(props)
    return W("Rectangle", id, **p)[W("VerticalLayout", padding="18px", spacing="12px", alignment="start")[children]]


def build_main(ide, path):
    ui = Form(ide, path)
    ui.clear(props=())
    icons = {n: ui.icon(n) for n in [
        "list", "map", "mountain-snow", "settings", "footprints", "bike", "mountain", "person-standing", "activity",
        "upload", "download", "trash-2", "plus", "minus", "maximize", "rotate-3d", "arrow-left", "sparkles",
        "folder-open"]}
    I = lambda n: icons[n]

    props = [
        ("compact", "bool", "self.width < 760px", "out"),
        ("page", "int", "0", "in-out"),
        ("toast", "string", q(""), "in-out"),
        ("busy_note", "string", q(""), "in"),
        # Activities
        ("activities", "[ActivityItem]", '[{ id: 1, name: "Lauterbrunnen ridge", sport: "Hike", kind: 3, color: #0d9488, when: "Sunday, December 6 · 08:00", distance: "12.4 km", time: "4:12:30", climb: "↑ 964 m" }, { id: 2, name: "Thames bridges loop", sport: "Run", kind: 1, color: #f97316, when: "Thursday, December 3 · 07:00", distance: "8.1 km", time: "42:10", climb: "↑ 21 m" }]', "in"),
        ("list_note", "string", q("4 activities · 2026"), "in"),
        ("totals", "[Stat]", '[{ label: "Last 30 days", value: "4", unit: "activities" }, { label: "Distance", value: "71.3", unit: "km" }, { label: "Moving time", value: "9:41" }, { label: "Climb", value: "1,840", unit: "m" }]', "in"),
        ("sport_icons", "[image]", f'[{I("activity")}, {I("footprints")}, {I("bike")}, {I("mountain")}, {I("person-standing")}]', "in"),
        # The activity
        ("has_track", "bool", "true", "in"),
        ("t_name", "string", q("Lauterbrunnen ridge"), "in"),
        ("t_note", "string", q("Hike · Sunday, December 6, 2026 · 08:00"), "in"),
        ("stats", "[Stat]", '[{ label: "Distance", value: "12.4", unit: "km" }, { label: "Moving time", value: "4:12:30" }]', "in"),
        ("zones", "[Zone]", "[]", "in"),
        ("splits", "[SplitItem]", "[]", "in"),
        ("split_title", "string", q("Splits per kilometre"), "in"),
        ("colour_by", "int", "0", "in-out"),
        ("colour_note", "string", q(""), "in"),
        ("cursor_note", "string", q(""), "in"),
        ("ele_top", "string", q("1,750 m"), "in"),
        ("ele_bottom", "string", q("800 m"), "in"),
        ("dist_end", "string", q("12.4 km"), "in"),
        ("tiles_on", "bool", "true", "in-out"),
        ("delete_armed", "bool", "false", "in-out"),
        # 3D
        ("scene_note", "string", q("Terrain from elevation data"), "in"),
        ("exaggerate", "int", "1", "in-out"),
        ("spinning", "bool", "false", "in-out"),
        # Settings
        ("units", "int", "0", "in-out"),
        ("max_hr", "int", "185", "in-out"),
        ("zones_note", "string", q("Zones: below 111, 111–129, 130–148, 149–166, 167 and up"), "in"),
        ("cache_note", "string", q("Map and elevation tiles kept: 12 MB"), "in"),
    ]
    for name, ty, default, vis in props:
        ui.prop(name, ty, default, vis)

    for name, params in [
        ("page_changed", [("index", "int")]), ("activity_clicked", [("id", "int")]), ("import_files", []),
        ("delete_activity", []), ("export_gpx", []), ("colour_changed", []),
        ("map_pointer", [("kind", "int"), ("x", "float"), ("y", "float")]),
        ("map_wheel", [("dy", "float"), ("x", "float"), ("y", "float")]),
        ("map_zoom", [("steps", "int"), ("x", "float"), ("y", "float")]), ("map_fit", []),
        ("profile_hover", [("x", "float")]), ("profile_leave", []),
        ("scene_fit", []), ("spin_toggled", []), ("exaggerate_changed", []),
        ("units_changed", []), ("max_hr_changed", []), ("tiles_toggled", []), ("clear_cache", []),
        ("load_sample", []), ("tick", []),
    ]:
        ui.callback(name, params)

    ui.root(title=q("Track Explorer"), preferred_width="1280px", preferred_height="820px", min_width="360px",
            min_height="560px", background=BG, icon='@image-url("images/app-icon.svg")')
    ui.add("#", W("Timer", "ticker", interval="100ms", running="true", on={"triggered": Rust("tick")}))
    ui.add("#", W("Timer", "toast_timer", interval="3s", running='root.toast != ""', on={"triggered": 'root.toast = "";'}))

    ui.add("#", W("AdaptiveNav"))
    ui.x("designer.remove_widget", widget="home")
    ui.x("designer.remove_widget", widget="settings")
    for k, v in dict(
        title=q("Track Explorer"), subtitle="root.list_note", logo='@image-url("images/app-icon.svg")',
        pages='["Activities", "Map", "3D", "Settings"]',
        icons=f'[{I("list")}, {I("map")}, {I("mountain-snow")}, {I("settings")}]',
        current="<=> root.page", sidebar_background="#ffffff", sidebar_foreground="#374151",
        selected_background="#ccfbf1", selected_foreground="#134e4a", accent=ACCENT, sidebar_width="210px",
        content_background=BG,
    ).items():
        ui.set("nav", k, v)
    ui.handler("nav", "page-changed(index)", Rust("page_changed"))

    pad = f"{C} ? 12px : 24px"

    # ---- Activities ----
    acts = W("VerticalLayout", "acts", header="if nav.current == 0", padding=pad, padding_bottom="0px", spacing="14px")[
        W("HorizontalLayout", spacing="8px")[
            heading(q("Activities"), 'root.busy_note != "" ? root.busy_note : root.list_note'),
            button("import_btn", 'root.compact ? "" : "Import GPX or FIT"', Rust("import_files"), primary=True,
                   icon=I("upload"), y=MID),
        ],
        W("FlexboxLayout", "totals_box", spacing="10px")[
            W("StatTile", header="for s in root.totals", stat="s",
              width=f"{C} ? (totals_box.width - 10px) / 2 : (totals_box.width - 30px) / 4"),
        ],
        W("Rectangle", background="#ffffff", border_radius="12px", border_width="1px", border_color=LINE,
          vertical_stretch="1")[
            W("ListView", width="parent.width", height="parent.height")[
                W("ActivityRow", header="for a in root.activities", item="a", compact=C,
                  icon="root.sport-icons[a.kind]", on={"clicked(id)": Rust("activity_clicked")}),
            ],
            W("VerticalLayout", header="if root.activities.length == 0", alignment="center", spacing="12px",
              width="parent.width", height="parent.height", padding="24px")[
                W("Text", text=q("No activities yet. Import GPX or FIT files from your watch, phone or bike computer, or try the samples."),
                  font_size="14px", color=MUTED, horizontal_alignment="center", wrap="word-wrap"),
                W("HorizontalLayout", alignment="center", spacing="8px")[
                    button("empty_import", q("Import"), Rust("import_files"), primary=True, icon=I("upload")),
                    button("empty_sample", q("Sample activities"), Rust("load_sample"), icon=I("sparkles")),
                ],
            ],
        ],
        W("Rectangle", height="1px"),
    ]

    # ---- Map: the map, the profile, the numbers ----
    the_map = W("Rectangle", "map_box", vertical_stretch="1", min_height="220px", border_radius=f"{C} ? 0px : 12px",
                clip="true", background="#eceff3")[
        W("Canvas", "map", width="parent.width", height="parent.height"),
        W("TouchArea", "map_touch", width="parent.width", height="parent.height", mouse_cursor="move",
          on={"pointer-event(event)": "if event.kind == PointerEventKind.down { root.map-pointer(0, self.mouse-x / 1px, self.mouse-y / 1px); } else if event.kind == PointerEventKind.up { root.map-pointer(2, self.mouse-x / 1px, self.mouse-y / 1px); } else if event.kind == PointerEventKind.move && self.pressed { root.map-pointer(1, self.mouse-x / 1px, self.mouse-y / 1px); }",
              "scroll-event(event)": "root.map-wheel(event.delta-y / 1px, self.mouse-x / 1px, self.mouse-y / 1px); return accept;",
              "double-clicked": "root.map-zoom(1, self.mouse-x / 1px, self.mouse-y / 1px);"}),
        W("VerticalLayout", x="parent.width - 46px", y="10px", width="36px", spacing="6px")[
            button("zoom_in", q(""), "root.map-zoom(1, map-box.width / 1px / 2, map-box.height / 1px / 2);", icon=I("plus")),
            button("zoom_out", q(""), "root.map-zoom(-1, map-box.width / 1px / 2, map-box.height / 1px / 2);", icon=I("minus")),
            button("zoom_fit", q(""), Rust("map_fit"), icon=I("maximize")),
        ],
        W("Rectangle", header='if root.colour_note != ""', x="10px", y="10px", height="26px",
          width="min(self.preferred-width, parent.width - 70px)", border_radius="13px", background="#ffffffe6")[
            W("HorizontalLayout", padding_left="10px", padding_right="10px")[
                W("Text", text="root.colour_note", font_size="11px", color=INK, vertical_alignment="center", overflow="elide"),
            ],
        ],
        W("Rectangle", header="if root.tiles_on", x="parent.width - self.width", y="parent.height - self.height",
          width="self.preferred-width", height="18px", background="#ffffffcc")[
            W("HorizontalLayout", padding_left="6px", padding_right="6px")[
                W("Text", text=q("© OpenStreetMap contributors"), font_size="10px", color="#374151",
                  vertical_alignment="center"),
            ],
        ],
    ]
    the_profile = W("Rectangle", "profile_box", height=f"{C} ? 120px : 160px", background="#ffffff",
                    border_radius=f"{C} ? 0px : 12px", border_width=f"{C} ? 0px : 1px", border_color=LINE)[
        W("HorizontalLayout", padding="10px", spacing="8px")[
            W("VerticalLayout", width="58px")[
                W("Text", text="root.ele_top", font_size="10px", color=MUTED, horizontal_alignment="right"),
                W("Rectangle", vertical_stretch="1"),
                W("Text", text="root.ele_bottom", font_size="10px", color=MUTED, horizontal_alignment="right"),
            ],
            W("VerticalLayout", horizontal_stretch="1", spacing="4px")[
                W("Rectangle", vertical_stretch="1")[
                    W("Canvas", "profile", width="parent.width", height="parent.height"),
                    W("TouchArea", width="parent.width", height="parent.height",
                      on={"pointer-event(event)": "if event.kind == PointerEventKind.move || event.kind == PointerEventKind.down { root.profile-hover(self.mouse-x / 1px); } else if event.kind == PointerEventKind.cancel { root.profile-leave(); }",
                          "moved": "root.profile-hover(self.mouse-x / 1px);"}),
                ],
                W("HorizontalLayout")[
                    W("Text", text=q("0"), font_size="10px", color=MUTED),
                    W("Text", text="root.cursor_note", font_size="11px", font_weight="600", color=INK,
                      horizontal_stretch="1", horizontal_alignment="center", overflow="elide"),
                    W("Text", text="root.dist_end", font_size="10px", color=MUTED),
                ],
            ],
        ],
    ]
    header = W("HorizontalLayout", spacing="8px", padding_left=f"{C} ? 12px : 0px", padding_right=f"{C} ? 12px : 0px")[
        heading("root.t_name", "root.t_note"),
        W("ComboBox", model='["Plain", "Speed", "Heart rate", "Height"]', current_index="<=> root.colour_by",
          width=f"{C} ? 110px : 140px", on={"selected(value)": Rust("colour_changed")}),
        button("export_btn", 'root.compact ? "" : "GPX"', Rust("export_gpx"), icon=I("download"), y=MID),
        button("delete_btn", 'root.delete_armed ? "Press again" : ""', Rust("delete_activity"), danger=True,
               icon=I("trash-2"), y=MID),
    ]
    details = W("TrackDetails", stats="root.stats", zones="root.zones", splits="root.splits",
                split_title="root.split_title")
    track = W("VerticalLayout", "track", header="if nav.current == 1 && root.has_track",
              padding=f"{C} ? 0px : 24px", padding_top=f"{C} ? 12px : 24px", spacing=f"{C} ? 8px : 14px")[
        header,
        W("HorizontalLayout", spacing="16px", vertical_stretch="1")[
            W("VerticalLayout", spacing=f"{C} ? 0px : 14px", horizontal_stretch="1")[
                the_map, the_profile,
                W("ScrollView", "details_scroll", header=f"if {C}", height="40%")[
                    W("VerticalLayout", width="details_scroll.visible-width", padding="12px")[details],
                ],
            ],
            W("ScrollView", "side_scroll", header=f"if !{C}", width="330px")[
                W("VerticalLayout", width="side_scroll.visible-width - 12px")[
                    W("TrackDetails", stats="root.stats", zones="root.zones", splits="root.splits",
                      split_title="root.split_title"),
                ],
            ],
        ],
    ]
    no_track = W("VerticalLayout", header="if (nav.current == 1 || nav.current == 2) && !root.has_track",
                 alignment="center", spacing="12px", padding="24px")[
        W("Text", text=q("Pick an activity to see it on the map."), font_size="14px", color=MUTED,
          horizontal_alignment="center"),
        W("HorizontalLayout", alignment="center")[
            button("to_list", q("Activities"), "root.page = 0;", icon=I("list")),
        ],
    ]

    # ---- 3D ----
    scene = W("Rectangle", "scene_page", header="if nav.current == 2 && root.has_track", background="#0b1220")[
        W("View3D", "scene", width="parent.width", height="parent.height"),
        W("HorizontalLayout", x="0", y="0", width="parent.width", height="self.preferred-height", padding=pad,
          spacing="8px")[
            W("VerticalLayout", spacing="2px", horizontal_stretch="1")[
                W("Text", text="root.t_name", font_size=f"{C} ? 18px : 22px", font_weight="700", color="#ffffff",
                  overflow="elide"),
                W("Text", text="root.scene_note", font_size="12px", color="#cbd5e1", overflow="elide"),
            ],
            W("ComboBox", model='["Real heights", "Heights × 1.5", "Heights × 2", "Heights × 3"]',
              current_index="<=> root.exaggerate", width=f"{C} ? 118px : 140px",
              on={"selected(value)": Rust("exaggerate_changed")}),
            button("spin_btn", 'root.compact ? "" : root.spinning ? "Stop" : "Fly around"', Rust("spin_toggled"), icon=I("rotate-3d"), y=MID),
            button("scene_fit_btn", q(""), Rust("scene_fit"), icon=I("maximize"), y=MID),
        ],
    ]

    # ---- Settings ----
    settings = W("ScrollView", "set_scroll", header="if nav.current == 3")[
        W("VerticalLayout", width="set_scroll.visible-width", padding=pad, spacing="16px", alignment="start")[
            W("HorizontalLayout")[heading(q("Settings"), 'root.units == 0 ? "Kilometres and metres" : "Miles and feet"')],
            card("units_card",
                 W("Text", text=q("Units"), font_size="15px", font_weight="700", color=INK),
                 W("ComboBox", model='["Kilometres and metres", "Miles and feet"]', current_index="<=> root.units",
                   width="240px", on={"selected(value)": Rust("units_changed")})),
            card("hr_card",
                 W("Text", text=q("Heart rate"), font_size="15px", font_weight="700", color=INK),
                 W("HorizontalLayout", spacing="10px", alignment="start")[
                     W("Text", text=q("Your maximum"), font_size="13px", color=INK, vertical_alignment="center"),
                     W("SpinBox", value="<=> root.max_hr", minimum="120", maximum="230", width="120px",
                       on={"edited(value)": Rust("max_hr_changed")}),
                     W("Text", text=q("beats a minute"), font_size="13px", color=MUTED, vertical_alignment="center"),
                 ],
                 W("Text", text="root.zones_note", font_size="12px", color=MUTED, wrap="word-wrap")),
            card("map_card",
                 W("Text", text=q("Map and terrain"), font_size="15px", font_weight="700", color=INK),
                 W("Switch", text=q("Download map and elevation tiles"), checked="<=> root.tiles_on",
                   on={"toggled": Rust("tiles_toggled")}),
                 W("Text", text=q("Maps © OpenStreetMap contributors. Elevation: Mapzen Terrain Tiles (SRTM, GMTED, ETOPO1 and others) from the AWS Open Data Registry. Tiles are kept on this device, so a track you've seen works offline. Without them the map is a grid and the 3D ground is estimated from the track."),
                   font_size="12px", color=MUTED, wrap="word-wrap"),
                 W("Text", text="root.cache_note", font_size="12px", color=INK),
                 W("FlexboxLayout", spacing="8px")[
                     button("cache_btn", q("Clear the tiles"), Rust("clear_cache"), icon=I("trash-2")),
                 ]),
            card("sample_card",
                 W("Text", text=q("Samples"), font_size="15px", font_weight="700", color=INK),
                 W("Text", text=q("Four activities in real places: a hike in the Alps, a run along the Thames, a ride near Girona (a FIT file) and a walk in Lisbon."),
                   font_size="12px", color=MUTED, wrap="word-wrap"),
                 W("FlexboxLayout", spacing="8px")[
                     button("sample_btn", q("Add the sample activities"), Rust("load_sample"), icon=I("sparkles")),
                 ]),
        ],
    ]
    for pg in [acts, track, no_track, scene, settings]:
        ui.add("nav", pg)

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
