import React, { useMemo, useState } from "react";
import Icon from "../components/Icon";
import { useI18n } from "../i18n";
import { formatBytes } from "../format/bytes";
import { listDir, crumbs, search as searchFiles, parentOf } from "../format/tree";

/**
 * Dosyalar: uzak indeksin klasör gezgini.
 *
 * Sunucu düz yol listesi verir; klasör yapısı burada kurulur. Böylece
 * Telegram'da klasör diye bir şey olmasa da kullanıcı bildiği gibi gezinir.
 */
export default function FilesView({ engine, onDownload, onDelete }) {
  const { t } = useI18n();
  const { files, loadFiles } = engine;
  const [dir, setDir] = useState("");
  const [query, setQuery] = useState("");

  const total = useMemo(() => files.reduce((sum, file) => sum + (file.size || 0), 0), [files]);
  const view = useMemo(() => listDir(files, dir), [files, dir]);
  const found = useMemo(() => searchFiles(files, query), [files, query]);
  const searching = query.trim().length > 0;
  const trail = crumbs(dir);
  const rows = searching ? found.length : view.folders.length + view.files.length;

  const enter = (path) => { setDir(path); setQuery(""); };
  const up = () => enter(parentOf(dir));

  return (
    <section className="panel">
      <div className="card-head">
        <div>
          <h2>{t("files.title")}</h2>
          <div className="sub">
            {t("files.summary", { count: files.length, size: formatBytes(total) })}
          </div>
        </div>
        <div className="row">
          <input className="input search-input" value={query}
                 onChange={(event) => setQuery(event.target.value)}
                 placeholder={t("files.search")}/>
          <button className="btn ghost" onClick={loadFiles}>
            <Icon name="refresh" size={16}/> {t("files.refresh")}
          </button>
        </div>
      </div>

      {!searching && (
        <div className="crumbs">
          <button className="crumb" onClick={() => enter("")} title={t("files.root")}>
            <Icon name="folder" size={14}/> {t("files.root")}
          </button>
          {trail.slice(1).map((crumb) => (
            <React.Fragment key={crumb.path}>
              <span className="crumb-sep">/</span>
              <button className="crumb" onClick={() => enter(crumb.path)}>{crumb.name}</button>
            </React.Fragment>
          ))}
          {dir && (
            <button className="btn ghost crumb-up" onClick={up}>
              <Icon name="up" size={14}/> {t("files.up")}
            </button>
          )}
        </div>
      )}

      {rows === 0 ? (
        <div className="empty">
          <Icon name="files" size={40}/>
          <span>{searching ? t("files.noMatch") : t("files.emptyFolder")}</span>
        </div>
      ) : (
        <div className="table">
          <div className="tr head">
            <span>{searching ? t("files.colPath") : t("files.colName")}</span>
            <span>{t("files.colSize")}</span>
            <span className="align-end">{t("files.colActions")}</span>
          </div>

          {!searching && view.folders.map((folder) => (
            <div className="tr folder-row" key={folder.path} onClick={() => enter(folder.path)}>
              <span className="fname">
                <Icon name="folder" size={16}/>
                <span className="dir-name">{folder.name}</span>
                <span className="dir-meta">{t("files.items", { count: folder.count })}</span>
              </span>
              <span>{formatBytes(folder.size)}</span>
              <span className="tr-actions">
                <button className="mini" onClick={(event) => { event.stopPropagation(); enter(folder.path); }}>
                  <Icon name="folder" size={13}/> {t("files.open")}
                </button>
              </span>
            </div>
          ))}

          {(searching ? found : view.files).map((file) => (
            <div className="tr" key={file.id}>
              <span className="fname">
                <Icon name="file" size={16}/>
                {searching ? file.name : file.name.slice(dir ? dir.length + 1 : 0)}
              </span>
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
