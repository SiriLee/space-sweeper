import { Slot } from "@radix-ui/react-slot";
import { cva, type VariantProps } from "class-variance-authority";
import type { ButtonHTMLAttributes } from "react";
import { cn } from "../../lib/utils";

export const buttonVariants = cva(
  "inline-flex select-none items-center justify-center gap-2 whitespace-nowrap rounded-btn font-medium transition-[background-color,color,box-shadow,filter,transform] duration-150 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary/45 focus-visible:ring-offset-2 focus-visible:ring-offset-bg disabled:pointer-events-none disabled:opacity-40 active:translate-y-px",
  {
    variants: {
      variant: {
        default:
          "bg-primary text-white shadow-[0_6px_18px_-10px_rgba(11,107,203,0.9)] hover:bg-primary/90",
        success:
          "bg-[linear-gradient(180deg,#10b981_0%,#059669_100%)] text-white shadow-[0_8px_20px_-10px_rgba(5,150,105,0.85)] hover:brightness-105",
        secondary:
          "border border-border bg-surface text-fg shadow-[0_1px_2px_rgba(15,23,42,0.04)] hover:bg-surface-subtle",
        ghost: "text-muted hover:bg-surface-subtle hover:text-fg",
        outline: "border border-border text-fg hover:bg-surface-subtle",
        danger: "bg-danger text-white hover:bg-danger/90",
        link: "text-primary underline-offset-4 hover:underline",
      },
      size: {
        sm: "h-8 gap-1.5 px-3 text-[12.5px]",
        md: "h-9 px-4 text-[13px]",
        lg: "h-11 px-6 text-[14.5px]",
        icon: "h-9 w-9",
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
