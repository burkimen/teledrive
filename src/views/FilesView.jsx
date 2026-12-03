import React, { useState } from "react";
import Icon from "../components/Icon";
import { useI18n } from "../i18n";
import { formatBytes } from "../format/bytes";

export default function FilesView({ engine, onDownload, onDelete }) {
  const { t } = useI18n();
  const { files, loadFiles } = engine;
  const [search, setSearch] = useState("");
  const visible = files.filter((file) => file.name.toLowerCase().includes(search.toLowerCase()));
  const total = files.reduce((sum, file) => sum + (file.size || 0), 0);

  return (
    <section className="panel">
      <div className="card-head">
        <div>
          <h2>{t("files.title")}</h2>
          <div className="sub">{t("files.summary", { count: files.length, size: formatBytes(total) })}</div>
        </div>
        <div className="row">
          <input className="input search-input" value={search}
                 onChange={(event) => setSearch(event.target.value)}
                 placeholder={t("files.search")}/>
          <button className="btn ghost" onClick={loadFiles}>
            <Icon name="refresh" size={16}/> {t("files.refresh")}
          </button>
        </div>
      </div>

      {visible.length === 0 ? (
        <div className="empty">
          <Icon name="files" size={40}/>
          <span>{search ? t("files.noMatch") : t("files.empty")}</span>
        </div>
      ) : (
        <div className="table">
          <div className="tr head">
            <span>{t("files.colName")}</span>
            <span>{t("files.colSize")}</span>
            <span className="align-end">{t("files.colActions")}</span>
          </div>
          {visible.map((file) => (
            <div className="tr" key={file.id}>
              <span className="fname"><Icon name="file" size={16}/>{file.name}</span>
              <span>{formatBytes(file.size)}</span>
              <span className="tr-actions">
                <button className="mini" onClick={() => onDownload(file)}>
                  <Icon name="download" size={13}/> {t("files.download")}
                </button>
                <button className="mini danger" onClick={() => onDelete(file)}>
                  <Icon name="trash" size={13}/> {t("files.delete")}
                </button>
              </span>
            </div>
          ))}
        </div>
      )}
    </section>
  );
}
