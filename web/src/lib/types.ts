/** Wire types — mirrors `core/src/model.rs` (camelCase on the Rust side). */

export type Kind = "stream" | "channel" | "playlist";

export interface StreamCard {
  url: string;
  id: string;
  title: string;
  uploader: string;
  uploaderUrl: string | null;
  uploaderAvatar: string | null;
  thumbnail: string;
  duration: number;
  durationText: string;
  views: number | null;
  viewsText: string;
  uploadedText: string;
  kind: Kind;
  isLive: boolean;
  subscribersText: string;
  videoCount: number | null;
  itemCount: number;
}

export interface Page {
  items: StreamCard[];
  nextPage: string | null;
  suggestion: string | null;
}

export interface VideoFormat {
  itag: number;
  url: string;
  mime: string;
  codec: string;
  qualityLabel: string;
  width: number;
  height: number;
  fps: number;
  bitrate: number;
  contentLength: number;
  needsDecipher: boolean;
  audioTrackName: string | null;
}

export interface StreamInfo {
  id: string;
  url: string;
  title: string;
  uploader: string;
  uploaderUrl: string | null;
  uploaderAvatar: string | null;
  subscribersText: string;
  views: number | null;
  viewsText: string;
  likes: number | null;
  likesText: string;
  dislikesText: string;
  uploadDate: string;
  uploadedText: string;
  description: string;
  thumbnail: string;
  duration: number;
  isLive: boolean;
  formats: VideoFormat[];
  videoStreams: VideoFormat[];
  audioStreams: VideoFormat[];
  storyboardUrl: string;
  related: StreamCard[];
  nextPage: string | null;
  playerJsUrl: string | null;
  relatedUrl: string | null;
}

export interface ChannelTab {
  title: string;
  params: string | null;
}

export interface ChannelInfo {
  url: string;
  id: string;
  name: string;
  avatar: string | null;
  banner: string | null;
  description: string;
  subscribersText: string;
  tabs: ChannelTab[];
  items: StreamCard[];
  nextPage: string | null;
  tabParams: string | null;
}

export interface PlaylistInfo {
  url: string;
  id: string;
  name: string;
  uploader: string;
  uploaderUrl: string | null;
  thumbnail: string;
  description: string;
  streamCount: number;
  items: StreamCard[];
  nextPage: string | null;
}

export interface RpcResult<T> {
  ok: boolean;
  data?: T;
  error?: string;
}
