import type { ReactNode } from "react";

/** Shared section shell for the settings sheet. */
export function SettingsSection({
  icon,
  title,
  children,
}: {
  icon: ReactNode;
  title: string;
  children: ReactNode;
}) {
  return (
    <section className="border-b border-border py-4 first:pt-0 last:border-b-0 last:pb-0">
      <h3 className="mb-2 flex items-center gap-1.5 text-[11px] font-medium text-subtle">
        {icon}
        {title}
      </h3>
      {children}
    </section>
  );
}
