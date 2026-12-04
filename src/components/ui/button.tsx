import { Slot } from "@radix-ui/react-slot";
import { cva, type VariantProps } from "class-variance-authority";
import type { ButtonHTMLAttributes } from "react";
import { cn } from "../../lib/utils";

export const buttonVariants = cva(
  "inline-flex select-none items-center justify-center gap-1.5 whitespace-nowrap rounded-btn font-medium transition-[background-color,color,border-color,filter,opacity] duration-150 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary/35 focus-visible:ring-offset-2 focus-visible:ring-offset-bg disabled:pointer-events-none disabled:opacity-40",
  {
    variants: {
      variant: {
        default: "bg-primary text-on-primary hover:bg-primary-strong",
        success: "bg-primary text-on-primary hover:bg-primary-strong",
        secondary:
          "border border-border bg-surface text-fg hover:border-subtle/40 hover:bg-surface-subtle",
        ghost: "text-muted hover:bg-surface-subtle hover:text-fg",
        outline: "border border-border text-fg hover:bg-surface-subtle",
        danger: "bg-danger text-white hover:brightness-95",
        link: "h-auto px-0 text-primary underline-offset-4 hover:underline",
      },
      size: {
        sm: "h-8 gap-1 px-2.5 text-[12px]",
        md: "h-9 px-3.5 text-[13px]",
        lg: "h-10 px-5 text-[13.5px]",
        icon: "h-8 w-8",
      },
      pill: {
        true: "rounded-badge",
      },
    },
    defaultVariants: {
      variant: "default",
      size: "md",
    },
  },
);

export interface ButtonProps
  extends ButtonHTMLAttributes<HTMLButtonElement>,
    VariantProps<typeof buttonVariants> {
  asChild?: boolean;
}

export function Button({ className, variant, size, pill, asChild, ...props }: ButtonProps) {
  const Component = asChild ? Slot : "button";
  return <Component className={cn(buttonVariants({ variant, size, pill }), className)} {...props} />;
}
