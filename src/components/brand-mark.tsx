import { useId } from "react";
import { cn } from "../lib/utils";

/**
 * The application mark, matching `src-tauri/icons/icon.png`.
 *
 * Keeping this as an inline SVG (rather than a raster asset) keeps it crisp at
 * 20–64 px and lets both the header and the favicon share one source of truth.
 */
export function BrandMark({
  size = 28,
  className,
  decorative = false,
}: {
  size?: number;
  className?: string;
  decorative?: boolean;
}) {
  const uid = useId().replace(/:/g, "");
  const backgroundId = `ss-mark-bg-${uid}`;
  const shineId = `ss-mark-shine-${uid}`;

  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 1024 1024"
      className={cn("shrink-0", className)}
      role={decorative ? undefined : "img"}
      aria-hidden={decorative || undefined}
      aria-label={decorative ? undefined : "Space Sweeper"}
    >
      <defs>
        <linearGradient id={backgroundId} x1="0" y1="0" x2="820" y2="960" gradientUnits="userSpaceOnUse">
          <stop offset="0" stopColor="#1D4ED8" />
          <stop offset="0.55" stopColor="#0E9F9A" />
          <stop offset="1" stopColor="#10B981" />
        </linearGradient>
        <linearGradient id={shineId} x1="0" y1="0" x2="0" y2="1024" gradientUnits="userSpaceOnUse">
          <stop offset="0" stopColor="#ffffff" stopOpacity="0.22" />
          <stop offset="0.55" stopColor="#ffffff" stopOpacity="0" />
        </linearGradient>
      </defs>
      <rect x="52" y="52" width="920" height="920" rx="220" fill={`url(#${backgroundId})`} />
      <rect x="52" y="52" width="920" height="920" rx="220" fill={`url(#${shineId})`} />
      <path
        d="M 603 612 A 200 200 0 1 1 603 412"
        fill="none"
        stroke="#FFFFFF"
        strokeWidth="86"
        strokeLinecap="round"
        opacity="0.97"
      />
      <path
        d="M 728 300 l 15 50 l 50 15 l -50 15 l -15 50 l -15 -50 l -50 -15 l 50 -15 z"
        fill="#FFFFFF"
        opacity="0.96"
      />
      <path
        d="M 806 470 l 10 33 l 33 10 l -33 10 l -10 33 l -10 -33 l -33 -10 l 33 -10 z"
        fill="#FFFFFF"
        opacity="0.9"
      />
      <path
        d="M 720 610 l 8 26 l 26 8 l -26 8 l -8 26 l -8 -26 l -26 -8 l 26 -8 z"
        fill="#FFFFFF"
        opacity="0.82"
      />
    </svg>
  );
}
