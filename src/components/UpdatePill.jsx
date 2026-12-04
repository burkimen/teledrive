import React from "react";
import Icon from "./Icon";
import { useI18n } from "../i18n";

/**
 * Köşede duran güncelleme göstergesi. Yeni sürüm yoksa hiç çizilmez; varken
 * iş akışını kapatmaz, yalnız hatırlatır ve tek tıkla başlatır.
 */
export default function UpdatePill({ update, onInstall, onOpenAbout }) {
  const { t } = useI18n();
  if (!update?.latest) return null;

  const pct = update.total ? Math.round((update.progress / update.total) * 100) : 0;

  return (
    <div className={"update-pill" + (update.ready ? " attention" : "")}>
      <button className="update-pill-main" onClick={onOpenAbout} title={t("about.title")}>
        <Icon name="download" size={15}/>
        <span>
          {update.ready
            ? t("pill.ready", { version: update.latest })
            : t("pill.downloading", { pct })}
        </span>
      </button>
      {update.ready && (
        <button className="update-pill-go" onClick={onInstall} title={t("about.install")}>
          {t("pill.install")}
        </button>
      )}
    </div>
  );
}
