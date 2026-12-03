import React, { useState } from "react";
import SegmentedTabs from "../components/SegmentedTabs";
import AccountPanel from "./settings/AccountPanel";
import DrivePanel from "./settings/DrivePanel";
import LogsPanel from "./settings/LogsPanel";
import AppPanel from "./settings/AppPanel";
import { useI18n } from "../i18n";

export default function SettingsView(props) {
  const { t } = useI18n();
  const [tab, setTab] = useState("account");

  const tabs = [
    { id: "account", icon: "user", label: t("tabs.account") },
    { id: "drive", icon: "drive", label: t("tabs.drive") },
    { id: "logs", icon: "terminal", label: t("tabs.logs") },
    { id: "app", icon: "settings", label: t("tabs.app") },
  ];

  return (
    <>
      <SegmentedTabs items={tabs} value={tab} onChange={setTab}/>
      {tab === "account" && <AccountPanel {...props} onGoOverview={props.onGoOverview}/>}
      {tab === "drive" && <DrivePanel {...props}/>}
      {tab === "logs" && <LogsPanel status={props.engine.status}/>}
      {tab === "app" && <AppPanel {...props}/>}
    </>
  );
}
