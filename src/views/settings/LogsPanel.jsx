import React, { useState } from "react";
import { useI18n } from "../../i18n";

export default function LogsPanel({ status }) {
  const { t } = useI18n();
  const [search, setSearch] = useState("");
  const logs = status.logs || [];
  const needle = search.toLocaleLowerCase();
  const visible = logs.filter((line) => line.toLocaleLowerCase().includes(needle));

  return (
    <section className="panel">
      <div className="card-head">
        <div>
          <h2>{t("logs.title")}</h2>
          <div className="sub">{t("logs.sub", { count: logs.length })}</div>
        </div>
        <input className="input search-input wide" value={search}
               onChange={(event) => setSearch(event.target.value)}
               placeholder={t("logs.search")}/>
      </div>
      <div className="logbox">
        {visible.length > 0
          ? visible.map((line, index) => <div key={index}>{line}</div>)
          : <div>{t("logs.empty")}</div>}
      </div>
    </section>
  );
}
