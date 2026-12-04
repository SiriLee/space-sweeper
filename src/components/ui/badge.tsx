import { cva, type VariantProps } from "class-variance-authority";
import type { HTMLAttributes } from "react";
import { cn } from "../../lib/utils";

const badgeVariants = cva(
  "inline-flex items-center gap-1 rounded-badge border px-2 py-0.5 text-[11px] font-medium leading-4",
  {
    variants: {
      tone: {
        neutral: "border-border bg-surface-subtle text-muted",
        blue: "border-primary/20 bg-primary-soft text-primary",
        green: "border-emerald/20 bg-emerald-soft text-emerald",
        amber: "border-amber/20 bg-amber-soft text-amber",
        red: "border-danger/20 bg-danger-soft text-danger",
        purple: "border-[color:var(--pack-dev)]/20 bg-[color:var(--pack-dev-soft)] text-[color:var(--pack-dev)]",
      },
    },
    defaultVariants: { tone: "neutral" },
  },
);

export interface BadgeProps
  extends HTMLAttributes<HTMLSpanElement>,
    VariantProps<typeof badgeVariants> {}

export function Badge({ className, tone, ...props }: BadgeProps) {
  return <span className={cn(badgeVariants({ tone }), className)} {...props} />;
}
