import { EmptyState, PageTitle } from "@/components/common";
import { useT, type Text } from "@/lib/i18n";

export function Pending({ title }: { title: Text }) {
  const t = useT();
  return (
    <>
      <PageTitle title={t(title)} />
      <EmptyState title={t("Not built yet")} body={t("This part of PC Inspect is still in development.")} />
    </>
  );
}
