"""Podcast & Music Player: the main window, made in the designer."""
from builder import Form, W, q, Rust

BG = "#0e0f13"
SURFACE = "#171920"
RAISED = "#1f222b"
LINE = "#2a2e39"
INK = "#f4f4f5"
MUTED = "#9ca3af"
FAINT = "#6b7280"
ACCENT = "#f43f5e"
C = "root.compact"

ALBUMS = ('[{ id: 1, title: "Night Drive", artist: "Aurora Lane", tint: #6366f1, letters: "ND" }, '
          '{ id: 2, title: "Paper Boats", artist: "The Linden Trio", tint: #0ea5e9, letters: "PB" }, '
          '{ id: 3, title: "Low Tide", artist: "Mara Okafor", tint: #14b8a6, letters: "LT" }, '
          '{ id: 4, title: "Copper Sky", artist: "Aurora Lane", tint: #f59e0b, letters: "CS" }]')
TRACKS = ('[{ id: 1, title: "Midnight Signal", subtitle: "Aurora Lane · Night Drive", length: "3:42", number: "1", tint: #6366f1, letters: "ND", playing: true }, '
          '{ id: 2, title: "Neon Rain", subtitle: "Aurora Lane · Night Drive", length: "4:05", number: "2", tint: #6366f1, letters: "ND" }, '
          '{ id: 3, title: "Harbour Lights", subtitle: "The Linden Trio · Paper Boats", length: "2:58", number: "3", tint: #0ea5e9, letters: "PB" }]')
EPISODES = ('[{ id: 1, title: "Ep. 42: Shipping small", meta: "DEC 3 · 48 MIN", summary: "Why the smallest useful release beats the big launch.", heard: 0.35, state: 2, playing: true }, '
            '{ id: 2, title: "Ep. 41: Naming things", meta: "NOV 26 · 52 MIN", summary: "The second hardest problem, with examples.", state: 0 }, '
            '{ id: 3, title: "Ep. 40: Tests that help", meta: "NOV 19 · 45 MIN", summary: "", state: 2, played: true }]')


def button(id, text, on, primary=False, icon=None, danger=False, **props):
    p = dict(text=text, **props)
    if primary:
        p["primary"] = "true"
    if danger:
        p["danger"] = "true"
    if icon:
        p["icon"] = icon
    return W("ActionButton", id, on={"clicked": on}, **p)


def panel(id, *children, **props):
    p = dict(background=SURFACE, border_radius="16px", border_width="1px", border_color=LINE)
    p.update(props)
    return W("Rectangle", id, **p)[W("VerticalLayout", padding="18px", spacing="12px", alignment="start")[children]]


def title(text, size=None):
    return W("Text", text=text, font_size=size or f"{C} ? 24px : 30px", font_weight="800", color=INK)


def build_main(ide, path):
    ui = Form(ide, path)
    ui.clear(props=())
    icons = {n: ui.icon(n) for n in [
        "disc-3", "music", "podcast", "settings", "play", "pause", "skip-forward", "skip-back", "shuffle",
        "repeat", "repeat-1", "rotate-ccw", "rotate-cw", "download", "chevron-down", "folder-open",
        "refresh-cw", "trash-2", "volume-2", "sparkles", "arrow-left", "plus", "list-music", "moon", "x"]}
    I = lambda n: icons[n]

    props = [
        ("compact", "bool", "self.width < 860px", "out"),
        ("page", "int", "0", "in-out"),
        ("toast", "string", q(""), "in-out"),
        # Albums
        ("albums", "[AlbumItem]", ALBUMS, "in"),
        ("albums_note", "string", q("4 albums · 31 songs"), "in"),
        ("album_open", "bool", "false", "in-out"),
        ("album", "AlbumItem", '{ title: "Night Drive", artist: "Aurora Lane", detail: "2024 · 8 songs · 31 min", tint: #6366f1, letters: "ND" }', "in"),
        ("album_tracks", "[TrackItem]", TRACKS, "in"),
        # Songs
        ("songs", "[TrackItem]", TRACKS, "in"),
        ("search", "string", q(""), "in-out"),
        ("songs_note", "string", q("31 songs"), "in"),
        # Podcasts
        ("shows", "[AlbumItem]", '[{ id: 1, title: "Small Batch", artist: "Dana & Lee", tint: #f43f5e, letters: "SB", badge: "3" }]', "in"),
        ("shows_note", "string", q("1 show · 3 new episodes"), "in"),
        ("show_open", "bool", "false", "in-out"),
        ("show", "AlbumItem", '{ title: "Small Batch", artist: "Dana & Lee", detail: "A weekly show about making software, slowly.", tint: #f43f5e, letters: "SB" }', "in"),
        ("episodes", "[EpisodeItem]", EPISODES, "in"),
        ("feed_url", "string", q(""), "in-out"),
        ("busy", "bool", "false", "in"),
        # Now playing
        ("has_track", "bool", "true", "in"),
        ("np", "TrackItem", '{ title: "Midnight Signal", subtitle: "Aurora Lane · Night Drive", tint: #6366f1, letters: "ND" }', "in"),
        ("playing", "bool", "true", "in"),
        ("position", "float", "0.32", "in"),
        ("pos_text", "string", q("1:11"), "in"),
        ("len_text", "string", q("3:42"), "in"),
        ("is_episode", "bool", "false", "in"),
        ("shuffle", "bool", "false", "in"),
        ("repeat", "int", "0", "in"),
        ("volume", "float", "0.8", "in-out"),
        ("np_open", "bool", "false", "in-out"),
        ("queue", "[TrackItem]", TRACKS, "in"),
        ("sleep_note", "string", q(""), "in"),
        # Settings
        ("music_dir", "string", q("~/Music"), "in"),
        ("library_note", "string", q("31 songs in 4 albums"), "in"),
        ("downloads_note", "string", q("3 episodes downloaded · 142 MB"), "in"),
        ("delete_armed", "bool", "false", "in-out"),
    ]
    for name, ty, default, vis in props:
        ui.prop(name, ty, default, vis)

    for name, params in [
        ("page_changed", [("index", "int")]), ("album_clicked", [("id", "int")]), ("play_album", [("shuffled", "bool")]),
        ("album_track_clicked", [("id", "int")]), ("song_clicked", [("id", "int")]), ("search_changed", []),
        ("show_clicked", [("id", "int")]), ("add_feed", []), ("refresh_feeds", []), ("unsubscribe", []),
        ("episode_clicked", [("id", "int")]), ("episode_download", [("id", "int")]), ("episode_mark", [("id", "int")]),
        ("toggle_play", []), ("next", []), ("previous", []), ("seek", [("value", "float")]),
        ("skip", [("seconds", "int")]), ("toggle_shuffle", []), ("cycle_repeat", []), ("volume_changed", []),
        ("queue_clicked", [("id", "int")]), ("sleep", []), ("choose_music", []), ("rescan", []),
        ("load_sample", []), ("delete_downloads", []), ("tick", []),
    ]:
        ui.callback(name, params)

    ui.root(title=q("Podcast & Music Player"), preferred_width="1280px", preferred_height="820px", min_width="360px",
            min_height="560px", background=BG, icon='@image-url("images/app-icon.svg")')

    # A dark app: the standard widgets (the search boxes) are drawn dark too.
    ui.handler("#", "init", "Palette.color-scheme = ColorScheme.dark;")
    ui.add("#", W("Timer", "ticker", interval="250ms", running="true", on={"triggered": Rust("tick")}))
    ui.add("#", W("Timer", "toast_timer", interval="3s", running='root.toast != ""',
                  on={"triggered": 'root.toast = "";'}))

    ui.add("#", W("AdaptiveNav"))
    ui.x("designer.remove_widget", widget="home")
    ui.x("designer.remove_widget", widget="settings")
    for k, v in dict(
        title=q("Player"), subtitle=q("Music & podcasts"), logo='@image-url("images/app-icon.svg")',
        pages='["Albums", "Songs", "Podcasts", "Settings"]',
        icons=f'[{I("disc-3")}, {I("music")}, {I("podcast")}, {I("settings")}]',
        current="<=> root.page", sidebar_background="#0b0c10", sidebar_foreground=MUTED,
        selected_background=RAISED, selected_foreground=INK, accent=ACCENT, sidebar_width="220px",
        content_background=BG, divider_color=LINE,
    ).items():
        ui.set("nav", k, v)
    ui.handler("nav", "page-changed(index)", Rust("page_changed"))

    pad = f"{C} ? 16px : 32px"

    # Albums: a grid; an album's songs over it when one is open.
    albums_page = W("ScrollView", "albums_scroll", header="if nav.current == 0 && !root.album_open")[
        W("VerticalLayout", width="albums_scroll.visible-width", padding=pad, spacing="18px", alignment="start")[
            W("HorizontalLayout", spacing="12px")[
                W("VerticalLayout", spacing="2px", horizontal_stretch="1")[
                    title(q("Albums")),
                    W("Text", text="root.albums_note", font_size="13px", color=MUTED),
                ],
                button("shuffle_all", q("Shuffle all"), "root.play-album(true);", icon=I("shuffle"),
                       y="(parent.height - self.height) / 2", header=f"if !{C}"),
            ],
            W("FlexboxLayout", "album_grid", spacing=f"{C} ? 14px : 22px")[
                W("AlbumTile", header="for a in root.albums", item="a",
                  width=f"{C} ? (album_grid.width - 14px) / 2 : 180px",
                  on={"clicked(id)": Rust("album_clicked")}),
            ],
            W("VerticalLayout", header="if root.albums.length == 0", spacing="12px", padding_top="40px",
              alignment="center")[
                W("Text", text=q("No music yet. Choose your music folder, or add the sample songs."),
                  font_size="14px", color=MUTED, horizontal_alignment="center", wrap="word-wrap"),
                W("HorizontalLayout", alignment="center", spacing="8px")[
                    button("empty_choose", q("Choose a folder"), Rust("choose_music"), primary=True, icon=I("folder-open")),
                    button("empty_sample", q("Add sample songs"), Rust("load_sample"), icon=I("sparkles")),
                ],
            ],
        ],
    ]

    album_page = W("ScrollView", "album_scroll", header="if nav.current == 0 && root.album_open")[
        W("VerticalLayout", width="album_scroll.visible-width", padding=pad, spacing="18px", alignment="start")[
            W("HorizontalLayout")[
                button("album_back", q("Albums"), "root.album-open = false;", icon=I("arrow-left")),
                W("Rectangle", horizontal_stretch="1"),
            ],
            W("FlexboxLayout", "album_head", spacing="24px", cross_axis_alignment="end")[
                W("Cover", image="root.album.cover", has_image="root.album.has_cover", tint="root.album.tint",
                  letters="root.album.letters", width=f"{C} ? 160px : 220px", height=f"{C} ? 160px : 220px",
                  radius="16px"),
                W("VerticalLayout", spacing="6px", alignment="end", min_width="240px")[
                    W("Text", text=q("ALBUM"), font_size="11px", font_weight="700", color=FAINT),
                    W("Text", text="root.album.title", font_size=f"{C} ? 26px : 38px", font_weight="800",
                      color=INK, wrap="word-wrap"),
                    W("Text", text="root.album.artist", font_size="16px", font_weight="600", color=INK),
                    W("Text", text="root.album.detail", font_size="13px", color=MUTED),
                    W("HorizontalLayout", spacing="10px", padding_top="10px", alignment="start")[
                        button("album_play", q("Play"), "root.play-album(false);", primary=True, icon=I("play")),
                        button("album_shuffle", q("Shuffle"), "root.play-album(true);", icon=I("shuffle")),
                    ],
                ],
            ],
            W("VerticalLayout", spacing="2px")[
                W("TrackRow", header="for t in root.album_tracks", item="t", show_cover="false",
                  on={"clicked(id)": Rust("album_track_clicked")}),
            ],
        ],
    ]

    songs_page = W("VerticalLayout", "songs_page", header="if nav.current == 1", padding=pad, spacing="14px")[
        W("HorizontalLayout", spacing="12px")[
            W("VerticalLayout", spacing="2px", horizontal_stretch="1")[
                title(q("Songs")),
                W("Text", text="root.songs_note", font_size="13px", color=MUTED),
            ],
        ],
        W("LineEdit", "song_search", text="<=> root.search", placeholder_text=q("Search songs, artists, albums"),
          on={"edited(text)": Rust("search_changed")}),
        W("ListView", "song_list", vertical_stretch="1")[
            W("TrackRow", header="for t in root.songs", item="t", on={"clicked(id)": Rust("song_clicked")}),
        ],
    ]

    shows_page = W("ScrollView", "shows_scroll", header="if nav.current == 2 && !root.show_open")[
        W("VerticalLayout", width="shows_scroll.visible-width", padding=pad, spacing="18px", alignment="start")[
            W("HorizontalLayout", spacing="12px")[
                W("VerticalLayout", spacing="2px", horizontal_stretch="1")[
                    title(q("Podcasts")),
                    W("Text", text="root.shows_note", font_size="13px", color=MUTED),
                ],
                button("refresh_btn", q(""), Rust("refresh_feeds"), icon=I("refresh-cw"),
                       y="(parent.height - self.height) / 2"),
            ],
            W("HorizontalLayout", spacing="8px")[
                W("LineEdit", "feed_edit", text="<=> root.feed_url",
                  placeholder_text=q("Paste a podcast's feed address (https://…/feed.xml)"), horizontal_stretch="1",
                  on={"accepted(text)": Rust("add_feed")}),
                button("add_feed_btn", 'root.busy ? "Adding…" : "Subscribe"', Rust("add_feed"), primary=True,
                       icon=I("plus"), enabled="!root.busy"),
            ],
            W("FlexboxLayout", "show_grid", spacing=f"{C} ? 14px : 22px")[
                W("AlbumTile", header="for s in root.shows", item="s",
                  width=f"{C} ? (show_grid.width - 14px) / 2 : 180px",
                  on={"clicked(id)": Rust("show_clicked")}),
            ],
            W("Text", header="if root.shows.length == 0",
              text=q("No podcasts yet. Paste a feed address above: every podcast has one, usually under \"RSS\" on its website."),
              font_size="13px", color=MUTED, wrap="word-wrap"),
        ],
    ]

    show_page = W("ScrollView", "show_scroll", header="if nav.current == 2 && root.show_open")[
        W("VerticalLayout", width="show_scroll.visible-width", padding=pad, spacing="18px", alignment="start")[
            W("HorizontalLayout", spacing="8px")[
                button("show_back", q("Podcasts"), "root.show-open = false;", icon=I("arrow-left")),
                W("Rectangle", horizontal_stretch="1"),
                button("unsub_btn", q("Unsubscribe"), Rust("unsubscribe"), danger=True),
            ],
            W("FlexboxLayout", "show_head", spacing="24px", cross_axis_alignment="end")[
                W("Cover", image="root.show.cover", has_image="root.show.has_cover", tint="root.show.tint",
                  letters="root.show.letters", width=f"{C} ? 140px : 180px", height=f"{C} ? 140px : 180px",
                  radius="16px"),
                W("VerticalLayout", spacing="6px", alignment="end", min_width="240px", horizontal_stretch="1")[
                    W("Text", text=q("PODCAST"), font_size="11px", font_weight="700", color=FAINT),
                    W("Text", text="root.show.title", font_size=f"{C} ? 24px : 34px", font_weight="800", color=INK,
                      wrap="word-wrap"),
                    W("Text", text="root.show.artist", font_size="15px", font_weight="600", color=INK),
                    W("Text", text="root.show.detail", font_size="13px", color=MUTED, wrap="word-wrap",
                      max_lines="4"),
                ],
            ],
            W("VerticalLayout", spacing="2px")[
                W("EpisodeRow", header="for e in root.episodes", item="e", play_icon=I("play"),
                  download_icon=I("download"),
                  on={"clicked(id)": Rust("episode_clicked"), "download(id)": Rust("episode_download"),
                      "mark(id)": Rust("episode_mark")}),
            ],
        ],
    ]

    settings_page = W("ScrollView", "set_scroll", header="if nav.current == 3")[
        W("VerticalLayout", width="set_scroll.visible-width", padding=pad, spacing="16px", alignment="start")[
            title(q("Settings")),
            panel("music_card",
                  W("Text", text=q("Music"), font_size="15px", font_weight="700", color=INK),
                  W("Text", text=q("Songs come from a folder (and the folders inside it): MP3, M4A, FLAC, Ogg and WAV. Album art comes from the files, or a cover.jpg beside them."),
                    font_size="13px", color=MUTED, wrap="word-wrap"),
                  W("Text", text="root.music_dir", font_size="13px", font_weight="600", color=INK, overflow="elide"),
                  W("Text", text="root.library_note", font_size="12px", color=MUTED),
                  W("FlexboxLayout", spacing="8px")[
                      button("choose_btn", q("Choose a folder"), Rust("choose_music"), icon=I("folder-open")),
                      button("rescan_btn", q("Look again"), Rust("rescan"), icon=I("refresh-cw")),
                      button("sample_btn", q("Add the sample songs"), Rust("load_sample"), icon=I("sparkles")),
                  ]),
            panel("pod_card",
                  W("Text", text=q("Podcasts"), font_size="15px", font_weight="700", color=INK),
                  W("Text", text=q("Episodes are downloaded to play offline; each remembers where you stopped."),
                    font_size="13px", color=MUTED, wrap="word-wrap"),
                  W("Text", text="root.downloads_note", font_size="12px", color=MUTED),
                  W("FlexboxLayout", spacing="8px")[
                      button("del_dl_btn", 'root.delete_armed ? "Press again to delete them" : "Delete downloads"',
                             Rust("delete_downloads"), danger=True, icon=I("trash-2")),
                  ]),
        ],
    ]

    # The mini player: under every page.
    mini = W("Rectangle", "mini", header="if root.has_track", height=f"{C} ? 64px : 76px", background=SURFACE,
             border_width="1px", border_color=LINE)[
        W("TouchArea", "mini_area", header=f"if {C}", mouse_cursor="pointer", on={"clicked": "root.np-open = true;"}),
        W("HorizontalLayout", padding_left="14px", padding_right="14px", spacing="12px")[
            W("Cover", image="root.np.cover", has_image="root.np.has_cover", tint="root.np.tint",
              letters="root.np.letters", width=f"{C} ? 44px : 52px", height=f"{C} ? 44px : 52px", radius="8px",
              y="(parent.height - self.height) / 2")[
                W("TouchArea", mouse_cursor="pointer", on={"clicked": "root.np-open = true;"}),
            ],
            W("VerticalLayout", header=f"if {C}", alignment="center", spacing="2px", horizontal_stretch="1")[
                W("Text", text="root.np.title", font_size="14px", font_weight="600", color=INK, overflow="elide"),
                W("Text", text="root.np.subtitle", font_size="12px", color=MUTED, overflow="elide"),
            ],
            W("VerticalLayout", header=f"if !{C}", alignment="center", spacing="2px", width="240px")[
                W("Text", text="root.np.title", font_size="14px", font_weight="600", color=INK, overflow="elide"),
                W("Text", text="root.np.subtitle", font_size="12px", color=MUTED, overflow="elide"),
            ],
            W("HorizontalLayout", header=f"if !{C}", horizontal_stretch="1", spacing="10px", alignment="center")[
                W("RoundButton", header="if !root.is_episode", icon=I("shuffle"), size="34px", active="root.shuffle",
                  y="(parent.height - self.height) / 2", on={"clicked": Rust("toggle_shuffle")}),
                W("RoundButton", header="if root.is_episode", icon=I("rotate-ccw"), label=q("15"), size="38px",
                  y="(parent.height - self.height) / 2", on={"clicked": "root.skip(-15);"}),
                W("RoundButton", header="if !root.is_episode", icon=I("skip-back"), size="38px",
                  y="(parent.height - self.height) / 2", on={"clicked": Rust("previous")}),
                W("RoundButton", icon="root.playing ? " + I("pause") + " : " + I("play"), size="44px", filled="true",
                  y="(parent.height - self.height) / 2", on={"clicked": Rust("toggle_play")}),
                W("RoundButton", header="if !root.is_episode", icon=I("skip-forward"), size="38px",
                  y="(parent.height - self.height) / 2", on={"clicked": Rust("next")}),
                W("RoundButton", header="if root.is_episode", icon=I("rotate-cw"), label=q("30"), size="38px",
                  y="(parent.height - self.height) / 2", on={"clicked": "root.skip(30);"}),
                W("RoundButton", header="if !root.is_episode", icon="root.repeat == 2 ? " + I("repeat-1") + " : " + I("repeat"),
                  size="34px", active="root.repeat > 0", y="(parent.height - self.height) / 2",
                  on={"clicked": Rust("cycle_repeat")}),
                W("Text", text="root.pos_text", font_size="11px", color=FAINT, vertical_alignment="center",
                  horizontal_alignment="right", width="44px"),
                W("SeekBar", value="root.position", horizontal_stretch="1", max_width="420px",
                  y="(parent.height - self.height) / 2", on={"seek(value)": Rust("seek")}),
                W("Text", text="root.len_text", font_size="11px", color=FAINT, vertical_alignment="center", width="44px"),
            ],
            W("HorizontalLayout", header=f"if !{C}", spacing="8px", width="150px")[
                W("Image", source=I("volume-2"), colorize=MUTED, width="18px", height="18px",
                  y="(parent.height - self.height) / 2"),
                W("SeekBar", value="root.volume", horizontal_stretch="1", y="(parent.height - self.height) / 2",
                  on={"seek(value)": "root.volume = value; root.volume-changed();"}),
            ],
            W("RoundButton", header=f"if !{C}", icon=I("list-music"), size="36px", y="(parent.height - self.height) / 2",
              on={"clicked": "root.np-open = true;"}),
            W("RoundButton", header=f"if {C}", icon="root.playing ? " + I("pause") + " : " + I("play"), size="42px",
              filled="true", y="(parent.height - self.height) / 2", on={"clicked": Rust("toggle_play")}),
        ],
        W("Rectangle", header=f"if {C}", x="0", y="parent.height - 2px", height="2px",
          width="parent.width * root.position", background=ACCENT),
    ]

    content = W("VerticalLayout", "content", spacing="0px")[
        W("Rectangle", "pages", vertical_stretch="1")[
            albums_page, album_page, songs_page, shows_page, show_page, settings_page,
        ],
        mini,
    ]
    ui.add("nav", content)

    # Now playing: over everything; a big cover, the controls and the queue.
    now = W("Rectangle", "now_playing", header="if root.np_open", background="@linear-gradient(180deg, root.np.tint.darker(50%) 0%, " + BG + " 70%)")[
        W("TouchArea"),
        W("VerticalLayout", x="0", y="0", width="parent.width", height="parent.height",
          padding=f"{C} ? 18px : 36px", padding_top=f"({C} ? 18px : 28px) + root.safe-area-insets.top",
          padding_bottom=f"({C} ? 18px : 28px) + root.safe-area-insets.bottom", spacing="18px")[
            W("HorizontalLayout")[
                W("RoundButton", icon=I("chevron-down"), size="40px", on={"clicked": "root.np-open = false;"}),
                W("Text", text='root.is_episode ? "NOW PLAYING · PODCAST" : "NOW PLAYING"', font_size="11px",
                  font_weight="700", color=MUTED, horizontal_stretch="1", horizontal_alignment="center",
                  vertical_alignment="center"),
                W("RoundButton", icon=I("moon"), size="40px", active='root.sleep_note != ""',
                  on={"clicked": Rust("sleep")}),
            ],
            W("HorizontalLayout", spacing="40px", vertical_stretch="1")[
                W("VerticalLayout", spacing="16px", alignment="center", horizontal_stretch="1", max_width="560px")[
                    W("HorizontalLayout", alignment="center")[
                        W("Cover", "np_cover", image="root.np.cover", has_image="root.np.has_cover", tint="root.np.tint",
                          letters="root.np.letters", radius="18px",
                          width=f"min({C} ? 320px : 420px, root.width - 40px, root.height - 380px)", height="self.width"),
                    ],
                    W("VerticalLayout", spacing="4px")[
                        W("Text", text="root.np.title", font_size=f"{C} ? 22px : 26px", font_weight="800", color=INK,
                          wrap="word-wrap"),
                        W("Text", text="root.np.subtitle", font_size="15px", color=MUTED, wrap="word-wrap"),
                    ],
                    W("SeekBar", value="root.position", on={"seek(value)": Rust("seek")}),
                    W("HorizontalLayout")[
                        W("Text", text="root.pos_text", font_size="12px", color=FAINT, horizontal_stretch="1"),
                        W("Text", text="root.len_text", font_size="12px", color=FAINT),
                    ],
                    W("HorizontalLayout", spacing="18px", alignment="center")[
                        W("RoundButton", header="if !root.is_episode", icon=I("shuffle"), size="44px",
                          active="root.shuffle", y="(parent.height - self.height) / 2",
                          on={"clicked": Rust("toggle_shuffle")}),
                        W("RoundButton", header="if root.is_episode", icon=I("rotate-ccw"), label=q("15"), size="48px",
                          y="(parent.height - self.height) / 2", on={"clicked": "root.skip(-15);"}),
                        W("RoundButton", header="if !root.is_episode", icon=I("skip-back"), size="48px",
                          y="(parent.height - self.height) / 2", on={"clicked": Rust("previous")}),
                        W("RoundButton", icon="root.playing ? " + I("pause") + " : " + I("play"), size="68px",
                          filled="true", y="(parent.height - self.height) / 2", on={"clicked": Rust("toggle_play")}),
                        W("RoundButton", header="if !root.is_episode", icon=I("skip-forward"), size="48px",
                          y="(parent.height - self.height) / 2", on={"clicked": Rust("next")}),
                        W("RoundButton", header="if root.is_episode", icon=I("rotate-cw"), label=q("30"), size="48px",
                          y="(parent.height - self.height) / 2", on={"clicked": "root.skip(30);"}),
                        W("RoundButton", header="if !root.is_episode",
                          icon="root.repeat == 2 ? " + I("repeat-1") + " : " + I("repeat"), size="44px",
                          active="root.repeat > 0", y="(parent.height - self.height) / 2",
                          on={"clicked": Rust("cycle_repeat")}),
                    ],
                    W("Text", header='if root.sleep_note != ""', text="root.sleep_note", font_size="12px",
                      color=ACCENT, horizontal_alignment="center"),
                ],
                W("VerticalLayout", header=f"if !{C}", spacing="10px", width="360px")[
                    W("Text", text=q("UP NEXT"), font_size="11px", font_weight="700", color=MUTED),
                    W("ListView", vertical_stretch="1")[
                        W("TrackRow", header="for t in root.queue", item="t", on={"clicked(id)": Rust("queue_clicked")}),
                    ],
                    W("Text", header="if root.queue.length == 0", text=q("Nothing after this."), font_size="13px",
                      color=FAINT),
                ],
            ],
        ],
    ]
    ui.add("#", now)

    ui.add("#", W("Rectangle", "toast_box", header='if root.toast != ""', background="#ffffff", border_radius="10px",
                  width="min(self.preferred-width, parent.width - 32px)", height="44px",
                  x="(parent.width - self.width) / 2",
                  y=f"parent.height - self.height - ({C} ? 150px : 100px) - root.safe-area-insets.bottom")[
        W("HorizontalLayout", padding_left="16px", padding_right="16px")[
            W("Text", text="root.toast", color=BG, font_size="13px", font_weight="600", vertical_alignment="center",
              overflow="elide"),
        ],
    ])
    ui.save()
    return ui
