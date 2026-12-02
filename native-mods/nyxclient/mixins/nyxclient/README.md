# LumiNyx Client 1.7.4

LumiNyx Client is the renamed and restyled NyxClient: NyxRecorder + NyxReplay + a touch menu in a luminous
look (cyan-to-purple glass with soft glow). TikTok: @nyxraa.a (shown in the bottom bar and on Pengaturan > Tentang).

New in 1.7.4 (not tested with the game yet) [this build: built-in song removed, music card is a stub]:
- Media > Musik dan lirik: one card; Putar starts, pauses and resumes the song and lyrics together.
  "Ganti lirik" picks another .lrc; it follows the song.

New in 1.7.3 (not compiled or tested with the game yet):
- Built-in song (Media > Musik): play, pause, stop, volume. Its lyrics follow the audio if you put
  love_me_not.lrc in <game folder>/nyxlyrics/. No lyrics are included.

New in 1.7.2 (not compiled or tested with the game yet):
- Up and down buttons on every card page, and smooth scrolling.

New in 1.7.1 (not compiled or tested with the game yet):
- Six pages instead of nine: Home, Tempur, HUD, Tampilan, Media, Pengaturan. Similar features share a page,
  grouped in titled sections:
  Tempur = Dasar (Keystrokes, CPS, Darah tipis), Perlengkapan (armor, potion, item), Target.
  HUD = Performa (FPS, memori), Posisi dan waktu (koordinat, playtime), Info tambahan (ping, item baru, tab list).
  Tampilan = Menu (tema, efek cahaya), Layar (crosshair, shaders), HUD (posisi, gaya, warna teks, transparansi, bayangan, kotak extra).
  Media = Rekam layar, Replay kamera, Lirik. Pengaturan = reset, Tentang (TikTok), tutup menu.
  The old Extra page is gone; its cards moved to the page they belong to.
- A page longer than the screen scrolls one row at a time: mouse wheel (or touch scroll if the game sends it),
  a finger drag on the cards, or the bar at the right edge (tap or drag it). The page starts at the top
  when you change pages. Home's Lirik button opens Media at the Lirik section.
- The button numbers of NyxRecorder and NyxReplay are unchanged.

New in 1.7.0 (not compiled or tested with the game yet):
- New name in the menu, the notices, Options > Mods and the bottom bar. Ids, file names and commands are
  unchanged on purpose (mod id nyxclient, nyxclient.cfg, nyxextra.cfg, /nyx, nyxlyrics, nyxreplays), so old
  settings keep working.
- Luminous theme: the first theme is now "Lumi" (dark navy glass, cyan to purple). Other six themes are as before.
- Effect level on Tampilan > Efek cahaya, saved as fx= in nyxclient.cfg (default Medium):
  Low = no glow, no sparkles, no streaks, menu shows and hides at once (lightest, steadiest FPS).
  Medium = thin glow around the panel, corner brackets, emblem glow, pop animation and notice flash.
  High = Medium plus layered glow, drifting sparkles, streaks of light on the menu, notices and lyrics.
- Pages tidied from 10 to 9: Home, HUD (old Performance + Utility), Visual, PvP, Rekam, Lirik, Tampilan,
  Extra, Pengaturan. Pengaturan has a new Tentang card with the TikTok notice.
- The horizon-native.json "mixins" hash was left as it was; it is meant to be set when the mod is compiled.

Everything below is the history of NyxClient (now LumiNyx Client), kept for reference (page names in older notes may differ).

NyxRecorder 1.1.1 + NyxReplay 1.0.1 in one mod, with a touch menu in the LumiNyx Client look
(blue-purple glass with gradients, sidebar, drawn in 0.5-unit steps). The name and version sit in the bottom bar.

New in 1.6.6 (not yet compiled with the game):
- Extra page with three tabs. All new features are off by default and saved in nyxextra.cfg.
- PvP: armor/hand durability with a notice at 10% or less, potion effects, item counts and item cooldowns,
  health of the targeted player (only while the game shows their name tag), totems used.
- Info: ping, speed, in-game clock, new items (inventory increases while playing), a simple Tab list
  (up to 60 players, no faces, teams or scoreboard values).
- Look: text color, text shadow, Background opacity; icons and compact text for the extra boxes.
- Six more HUD editor boxes. Health above name tags is not included.
- Turn basic_hud off before compiling: both mods declare the same cooldown bridges.

New in 1.6.3:
- Two HUD styles, picked on Customization > Gaya HUD: Background (the old look, default) and Hotbar (see-through
  grey slots with a raised frame; a held key gets a thick white frame). It covers FPS/Memory, coordinates,
  Keystrokes and CPS. The lyrics pill, notices and menu are unchanged. Saved as hot= in nyxclient.cfg.
- PvP > Darah tipis (off by default): one notice at 3 hearts or less; ready again above 4 hearts.

New in 1.6.2:
- Nine pages in the sidebar. Every page but Home is a set of cards, one card per feature, with a color strip, a
  round icon, the name, a one-line description, an ON/OFF switch when the feature has one, a sample of what it
  shows, and its buttons. Colors: PvP orange, HUD info (FPS, memory, coordinates, playtime) blue, lyrics purple,
  Visual and Customization green; Recording and Settings follow the theme. The page title has a dot in the same
  color. Cards sit in two columns, so nothing needs scrolling.
- Atur posisi on a card opens the HUD editor with that box already picked.
- Lyrics have their own page, Lirik: Lagu (song name, Main/Jeda, Ganti lagu, Mulai/Jeda, Stop), Waktu lirik
  (Lebih lambat, Lebih cepat, the shift such as +0.5 detik), Tampilan (pill ON/OFF, Atur posisi) and Cara pakai.
- The lyrics pill now sits at the top center until you drag it. While it is up and in the way (upper third of
  the screen), notices start just below it.
- Quick settings on Home has a sixth button, Lirik, that opens the Lirik page.
- Customization has 7 theme swatches (tap one to pick it). Crosshair style and color are on Visual only.

New in 1.6.1:
- Lyric display: a pill on the HUD in the look of the notices (gradient rim, glass body, round emblem on the left,
  equalizer on the right, song-progress line). The current line is shown in capitals and the word being sung is lit
  in the accent gradient (the timing of the words is estimated from the line length). It shows synced lyrics from
  .lrc files. Put the files in <game folder>/nyxlyrics/ (the folder is made the first time
  you open the Lirik page or type /nyx l). The lyrics run on their own clock from the moment you press
  play: LumiNyx Client does not hear or control any music, so start your song at the same time. Use "Lebih
  cepat / Lebih lambat" on the Lirik page (half a second each tap) to fix the timing. Lines need
  [mm:ss.xx] stamps; several stamps on one line and the [offset:ms] tag work. The in-game font only draws what the game font has (no CJK).
- Menu: all lyric controls are on the Lirik page. Ganti lagu goes to the next .lrc and starts it.
- Commands: /nyx l list | /nyx l <no> (load and start) | /nyx l pause | /nyx l stop | /nyx l + | /nyx l -
- The lyrics pill is the fifth box of the HUD editor (drag, nudge, size x0.6 to x3.0). Until you move it, it sits
  at the top center. Its on/off and position are saved in nyxclient.cfg.

New in 1.6.0:
- Every theme has two accent colors (Biru blue to purple, Ungu purple to blue, Gelap grey, Merah red to orange,
  Hijau green to cyan, Pink pink to violet, Emas gold to orange). They drive the gradients: panel rim and body,
  brand card, active page, switched-on buttons, stat card bars, header line and footer line.
- The new emblem (white N with an orbit ring and sparkle) replaces the plain N, in the header and the brand card.
  It is drawn from polygons, so it follows the theme colors.
- Extra lines: corner brackets on the panel, a gradient line under the header and the card titles, stripes and
  two rings on the brand card, soft glows around the panel.
- Motion: the menu pops in (veil fades, panel grows with a small bounce, one streak of light crosses it) and
  shrinks away when closed. Notices drop in with a bounce, flash their edge, get a streak of light and a bar
  that shows the time left, and shrink out while the ones below glide up.
- Switched-on buttons (Keys ON, CPS ON, ...) are now gradient instead of only saying ON.

Menu: key N or /nyx. Pages: Home, Tempur, HUD, Tampilan, Media, Pengaturan. Tap the x or outside the panel to close.
- Home: brand card (N logo, LumiNyx Client name, version, description), FPS, Memory, Ping and Playtime cards, quick settings and news. Memory shows the game's RAM
  (read from /proc, Linux/Android; "-" elsewhere). Ping shows "-": the game only measures it with F3+3 on.
- PvP: Keystrokes (W A S D, space, left/right mouse) and CPS (clicks per second, left | right).
- Visual: the Crosshair card (on/off, style, color) and the Shaders card. Customization: the Tema card (Biru,
  Ungu, Gelap, Merah, Hijau, Pink, Emas) and the Posisi HUD card (Edit posisi, Reset posisi dan ukuran).
- HUD editor (Customization > Edit posisi, Atur posisi on a card, or HUD Editor on Home): drag the FPS/Memory, Koordinat,
  Keystrokes and CPS boxes anywhere on the screen; they snap to the center lines. Tap a box to pick it, then use
  the arrow buttons to nudge it left, up, down or right and the - / + buttons to make it smaller or bigger
  (x0.6 to x3.0). Selesai saves, Reset semua puts every box back in its corner at normal size. Escape also
  leaves the editor.
- Settings are saved by themselves in <game folder>/nyxclient.cfg (theme, crosshair, HUD on/off, HUD positions)
  and come back the next time the game starts. Settings > Reset semua pengaturan clears them.
- Messages of LumiNyx Client, NyxRecorder and NyxReplay show as small notices at the top of the screen instead of in
  the chat.
- Performance: FPS counter and Memory (MEM) counter on the HUD.
- Utility: the Koordinat card (coordinates on the HUD) and the Playtime card (with Reset playtime).
- Recording: every button of NyxRecorder (Rekam layar) and NyxReplay (Replay kamera), grouped in cards. Some
  labels are shortened to fit; the buttons and their numbers are the same.
  /nyx r <no> and /nyx p <no> press the same buttons from the chat box (the answer comes as a notice).
- Settings: the Reset pengaturan card and the Tutup menu card.
- Shaders is listed but not available yet (the button says so in a notice). There is no FPS Boost.
Options > Mods > LumiNyx Client has one button, Buka menu LumiNyx Client, that opens the same menu.

Recorder: F9, /nyxrec start | stop | status | res | fps | quality. Needs Vulkan, HDR and
Frame Generation off. Output: <game folder>/screenshots/NyxRecorder/
Replay: F8 record, F7 play/pause, F6 camera point, /nr ... Files: <game folder>/nyxreplays/
The player body stays visible during a replay by default (hide it with /nr body or the replay button).

If /nyx or F10 says LumiNyx Client is off, switch it on in Options > Mods. The menu opens a moment
after the command (once the chat is closed). Menu not opening within a few seconds says so in a notice.
