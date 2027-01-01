import type { Platform } from "../lib/api";

export const platformNames: Record<Platform, string> = { twitch: "Twitch", youtube: "YouTube", kick: "Kick" };

const marks: Record<Platform, { color: string; path: string }> = {
  twitch: {
    color: "text-[#a970ff]",
    path: "M11.571 4.714h1.715v5.143H11.57zm4.715 0H18v5.143h-1.714zM6 0L1.714 4.286v15.428h5.143V24l4.286-4.286h3.428L22.286 12V0zm14.571 11.143l-3.428 3.428h-3.429l-3 3v-3H6.857V1.714h13.714Z",
  },
  youtube: {
    color: "text-[#ff4e45]",
    path: "M23.498 6.186a3.016 3.016 0 0 0-2.122-2.136C19.505 3.545 12 3.545 12 3.545s-7.505 0-9.377.505A3.017 3.017 0 0 0 .502 6.186C0 8.07 0 12 0 12s0 3.93.502 5.814a3.016 3.016 0 0 0 2.122 2.136c1.871.505 9.376.505 9.376.505s7.505 0 9.377-.505a3.015 3.015 0 0 0 2.122-2.136C24 15.93 24 12 24 12s0-3.93-.502-5.814zM9.545 15.568V8.432L15.818 12l-6.273 3.568z",
  },
  kick: { color: "text-[#53fc18]", path: "M3 2h6v6h2V6h2V4h2V2h6v6h-2v2h-2v4h2v2h2v6h-6v-2h-2v-2h-2v-2H9v6H3z" },
};

export function PlatformIcon({ platform }: { platform: Platform }) {
  const { color, path } = marks[platform];
  return (
    <svg
      role="img" aria-label={platformNames[platform]} viewBox="0 0 24 24" fill="currentColor"
      className={`inline-block size-[1em] shrink-0 align-[-0.125em] ${color}`}
    >
      <path d={path} />
    </svg>
  );
}
