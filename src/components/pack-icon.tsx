import type { Pack } from "../types";
import { PACK_META } from "../lib/catalog";
import { cn } from "../lib/utils";

export function PackIcon({
  pack,
  className,
  size = "md",
}: {
  pack: Pack;
  className?: string;
  size?: "sm" | "md";
}) {
  const meta = PACK_META[pack];
  const Icon = meta.icon;
  return (
    <span
      aria-hidden="true"
      className={cn(
        "grid shrink-0 place-items-center rounded-[12px]",
        size === "md" ? "h-10 w-10" : "h-9 w-9",
        className,
      )}
      style={{ backgroundColor: `var(${meta.softVar})`, color: `var(${meta.tintVar})` }}
    >
      <Icon className={size === "md" ? "h-[19px] w-[19px]" : "h-[17px] w-[17px]"} strokeWidth={1.8} />
    </span>
  );
}
