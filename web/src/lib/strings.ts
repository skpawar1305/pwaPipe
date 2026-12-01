/**
 * UI strings, keyed by NewPipe's own `strings.xml` names.
 *
 * Keeping the Android resource names means the text can never silently drift
 * from upstream, and adding a locale later is a second file here rather than a
 * refactor. Only English is wired up for now.
 */
export const strings = {
  app_name: "pwaPipe",

  // Drawer / tabs
  menu_tabs: "Subscriptions",
  tab_trending: "Trending",
  tab_whats_new: "What's New",
  tab_subscriptions: "Subscriptions",
  tab_bookmarks: "Bookmarks",
  menu_trending: "Trending",
  menu_history: "History",
  menu_subscriptions: "Subscriptions",
  menu_bookmarks: "Bookmarks",
  menu_downloads: "Downloads",
  menu_settings: "Settings",
  menu_about: "About",

  // Toolbar
  search: "Search",
  search_hint: "Search",
  menu_search: "Search",
  drawer_header_service: "YouTube",
  action_settings: "Settings",
  appbar_title_network: "",

  // Detail / watch
  detail_controls_add_to: "Add To",
  detail_controls_background: "Background",
  detail_controls_popup: "Popup",
  detail_controls_download: "Download",
  detail_uploader_views: "views",
  detail_date: "",
  detail_tab_comments: "Comments",
  detail_tab_related: "Related",
  detail_tab_description: "Description",
  detail_position: "",
  detail_duration: "",
  short_view_count_text: "views",
  short_videos_count: "videos",
  short_subscribers: "subscribers",

  // Player
  player_speed: "{speed}x",
  player_no_captions: "No Captions",
  player_resolution: "{resolution}",
  player_audio_track: "Audio",
  player_background: "Background",
  player_popup: "Popup",
  player_fullscreen: "Fullscreen",
  player_paused: "Paused",
  player_quality: "Quality",
  player_audio_only: "Audio only",
  player_play: "Play",
  player_pause: "Pause",
  player_play_next: "Play next",
  player_play_previous: "Play previous",
  player_seek_forward: "Forward",
  player_seek_backward: "Rewind",

  // Lists / states
  empty_view_subscriptions: "Your subscriptions will show up here once you add some.",
  empty_view_bookmarks: "Videos you bookmark will show up here.",
  empty_view_history: "Videos you watch will show up here.",
  empty_view_search: "No results for this search",
  empty_view_channel: "This channel has no videos yet.",
  empty_view_playlist: "This playlist is empty.",
  error_dialog_title: "Something went wrong",
  error_retry: "Retry",
  error_network: "No connection to YouTube. Is the pwaPipe proxy running?",

  // Settings
  settings_theme: "Theme",
  settings_theme_light: "Light",
  settings_theme_dark: "Dark",
  settings_theme_black: "Black",
  settings_theme_system: "Auto",
  settings_appearance_title: "Appearance",
  settings_content_title: "Content",
  settings_video_audio_title: "Video and audio",
  settings_history_title: "History",
  settings_backup_title: "Backup and restore",
  settings_about_title: "About",
  settings_download_title: "Downloads",
  settings_notifications_title: "Notifications",
  settings_update_title: "Updates",
  settings_default_quality: "Default quality",
  settings_video_quality_none: "None",
  settings_proxy_url: "Proxy URL",
  settings_proxy_help: "Base URL of the pwaPipe proxy. In development this is /api.",
  settings_list_mode: "List layout",
  settings_list_mode_list: "List",
  settings_list_mode_card: "Card",
  settings_list_mode_grid: "Grid",
  settings_enable_playback: "Keep playing in background",
  settings_import: "Import subscriptions (JSON)",
  settings_export: "Export subscriptions",
  settings_clear_history: "Clear watch history",
  settings_clear_history_done: "Watch history cleared",
  settings_unavailable: "Not available in the browser",
  settings_unavailable_download:
    "pwaPipe uses the File System Access API where available. Downloads are not implemented yet.",
  settings_unavailable_notifications:
    "Background playback shows in the system media notification instead of a custom notification channel.",
  settings_unavailable_update:
    "pwaPipe is a web app: it updates when you reload, so there is no in-app updater.",
  settings_version: "Version",

  // Actions
  subscribe: "Subscribe",
  unsubscribe: "Unsubscribe",
  subscribed: "Subscribed",
  subscribe_count: "{count} subscribers",
  playlist_controls_play_all: "Play all",
  playlist_controls_enqueue: "Enqueue",
  channel_tab_videos: "Videos",
  channel_tab_shorts: "Shorts",
  channel_tab_live: "Live",
  channel_tab_playlists: "Playlists",
  channel_tab_about: "About",
  delete_history: "Delete",
  pause: "Pause",
  resume: "Resume",
  close: "Close",
  cancel: "Cancel",
  ok: "OK",
  yes: "Yes",
  no: "No",
  add_to_playlist: "Add to playlist",
  enqueue: "Enqueue",
  play_on_hold: "Play",
  undo: "Undo",
  removed: "Removed",
  channel_tab_search: "Search",
} as const;

export type StringKey = keyof typeof strings;

export const t = (key: StringKey): string => strings[key] ?? key;
