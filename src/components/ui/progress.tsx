import * as ProgressPrimitive from "@radix-ui/react-progress";
import { forwardRef, type ComponentPropsWithoutRef, type ElementRef } from "react";
import { cn } from "../../lib/utils";

type Tone = "primary" | "emerald" | "amber" | "danger" | "auto";

export interface ProgressProps
  extends Omit<ComponentPropsWithoutRef<typeof ProgressPrimitive.Root>, "value"> {
  value?: number | null;
  tone?: Tone;
  size?: "sm" | "md";
}

const toneClass: Record<Exclude<Tone, "auto">, string> = {
  primary: "bg-primary",
  emerald: "bg-emerald",
  amber: "bg-amber",
  danger: "bg-danger",
};

function resolveTone(value: number, tone: Tone): string {
  if (tone !== "auto") return toneClass[tone];
  if (value >= 95) return toneClass.danger;
  if (value >= 85) return toneClass.amber;
  return toneClass.primary;
}

export const Progress = forwardRef<
  ElementRef<typeof ProgressPrimitive.Root>,
  ProgressProps
>(({ className, value, tone = "primary", size = "md", ...props }, ref) => {
  const clamped = Math.min(100, Math.max(0, value ?? 0));
  return (
    <ProgressPrimitive.Root
      ref={ref}
      value={clamped}
      className={cn(
        "relative w-full overflow-hidden rounded-full bg-track",
        size === "sm" ? "h-1.5" : "h-2",
        className,
      )}
      {...props}
    >
      <ProgressPrimitive.Indicator
        className={cn(
          "h-full w-full rounded-full transition-transform duration-300 ease-out",
          resolveTone(clamped, tone),
        )}
        style={{ transform: `translateX(-${100 - clamped}%)` }}
      />
    </ProgressPrimitive.Root>
  );
});
Progress.displayName = "Progress";
