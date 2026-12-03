import React, { useState } from "react";
import SegmentedTabs from "../components/SegmentedTabs";
import GeneralPanel from "./settings/GeneralPanel";
import AccountPanel from "./settings/AccountPanel";
import DrivePanel from "./settings/DrivePanel";
import LogsPanel from "./settings/LogsPanel";
import { useI18n } from "../i18n";

export default function SettingsView(props) {
  const { t } = useI18n();
  const [tab, setTab] = useState("general");
  const authorized = props.engine.authorized;

  const tabs = [
    { id: "general", icon: "settings", label: t("tabs.general") },
    { id: "account", icon: "user", label: t("tabs.account") },
    { id: "drive", icon: "drive", label: t("tabs.drive") },
    { id: "logs", icon: "terminal", label: t("tabs.logs") },
  ];

  return (
    <>
      <SegmentedTabs items={tabs} value={tab} onChange={setTab}/>

      {tab === "general" && <GeneralPanel {...props}/>}

      {tab === "account" && (
        authorized
          ? <AccountPanel {...props} onGoOverview={props.onGoOverview}/>
          : <LockedPanel/>
      )}

      {tab === "drive" && (
        authorized
          ? <DrivePanel {...props}/>
          : <LockedPanel/>
      )}

      {tab === "logs" && <LogsPanel status={props.engine.status}/>}
    </>
  );
}

function LockedPanel() {
  const { t } = useI18n();
  return (
    <section className="panel">
      <div className="empty">
        <span>{t("setup.locked")}</span>
      </div>
    </section>
  );
}
