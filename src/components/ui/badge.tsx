import { cva, type VariantProps } from "class-variance-authority";
import type { HTMLAttributes } from "react";
import { cn } from "../../lib/utils";

const badgeVariants = cva(
  "inline-flex items-center gap-1 rounded-badge px-1.5 py-px text-[10.5px] font-medium leading-4",
  {
    variants: {
      tone: {
        neutral: "bg-surface-subtle text-muted",
        blue: "bg-primary-soft text-primary",
        green: "bg-emerald-soft text-emerald",
        amber: "bg-amber-soft text-amber",
        red: "bg-danger-soft text-danger",
        purple: "bg-surface-subtle text-muted",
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
