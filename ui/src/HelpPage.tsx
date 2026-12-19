import { useTranslation } from "react-i18next";
import HelpContent from "./HelpContent";

/** The page of the separate help window (help.html). */
export default function HelpPage() {
  const { t } = useTranslation();
  return (
    <div className="help-page">
      <div className="help-page-inner">
        <h1>{t("manual.title")}</h1>
        <HelpContent />
      </div>
    </div>
  );
}
