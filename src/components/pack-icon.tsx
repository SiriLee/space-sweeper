import { PACK_META } from "../lib/catalog";
import { cn } from "../lib/utils";
import type { Pack } from "../types";

export function PackIcon({
  pack,
  className,
  size = "md",
}: {
  pack: Pack;
  className?: string;
  size?: "sm" | "md";
}) {
  const Icon = PACK_META[pack].icon;
  return (
    <span
      aria-hidden="true"
      className={cn(
        "grid shrink-0 place-items-center rounded-[9px] bg-surface-subtle text-muted",
        size === "md" ? "h-9 w-9" : "h-8 w-8",
        className,
      )}
    >
      <Icon className={size === "md" ? "h-4 w-4" : "h-3.5 w-3.5"} strokeWidth={1.7} />
    </span>
  );
}
