import { useState } from "react";
import { Button, Space, Typography, Modal, Radio, Alert } from "antd";
import {
  DeleteOutlined,
  ClearOutlined,
  CheckSquareOutlined,
  ReloadOutlined,
  WarningOutlined,
  SafetyCertificateOutlined,
} from "@ant-design/icons";
import { openUrl, revealItemInDir } from "@tauri-apps/plugin-opener";
import { SYNTHID_CHECK_URL } from "../../config";

const { Text } = Typography;

type SaveMode = "new" | "override";

interface Props {
  totalRemovable: number;
  showExifWarning: boolean;
  selectedCount: number;
  saving: boolean;
  fileType: string;
  filePath: string;
  onSelectAll: () => void;
  onClear: () => void;
  onRefetch: () => void;
  onDelete: (overwrite: boolean) => void;
}

export function ActionToolbar({
  totalRemovable,
  showExifWarning,
  selectedCount,
  saving,
  fileType,
  filePath,
  onSelectAll,
  onClear,
  onRefetch,
  onDelete,
}: Props) {
  const [modalOpen, setModalOpen] = useState(false);
  const [saveMode, setSaveMode] = useState<SaveMode>("new");
  const [synthIdOpen, setSynthIdOpen] = useState(false);
  const [synthIdError, setSynthIdError] = useState<string | null>(null);
  const isImage = fileType.startsWith("Image");

  const handleSynthIdCheck = async () => {
    setSynthIdError(null);
    try {
      await revealItemInDir(filePath);
      await openUrl(SYNTHID_CHECK_URL);
      setSynthIdOpen(false);
    } catch (e) {
      setSynthIdError(String(e));
    }
  };

  const hasSelection = selectedCount > 0;

  const handleConfirm = () => {
    setModalOpen(false);
    onDelete(saveMode === "override");
  };

  return (
    <>
      <div className="action-toolbar">
        <Space size="small" align="center">
          <Text style={{ color: "var(--secondary)", fontSize: 13, minWidth: 100 }}>
            {selectedCount} / {totalRemovable} selected
          </Text>
          <Button aria-label="Select all"
            size="small"
            icon={<CheckSquareOutlined />}
            onClick={onSelectAll}
            disabled={totalRemovable === 0}
          >
            Select all
          </Button>
          <Button aria-label="Clear"
            size="small"
            icon={<ClearOutlined />}
            onClick={onClear}
            disabled={selectedCount === 0}
          >
            Clear
          </Button>
        </Space>

        <Space size="small">
          <Button aria-label="Refetch"
            size="small"
            icon={<ReloadOutlined />}
            onClick={onRefetch}
            disabled={saving}
            title="Re-read metadata from file"
          >
            Refetch
          </Button>

          {isImage && (
            <Button aria-label="Check SynthID"
              size="small"
              icon={<SafetyCertificateOutlined />}
              onClick={() => setSynthIdOpen(true)}
              title="Check for a SynthID watermark with Google's detector (opens your browser)"
            >
              Check SynthID
            </Button>
          )}

          <Button aria-label="Remove fields"
            type="primary"
            icon={<DeleteOutlined />}
            disabled={!hasSelection || saving}
            loading={saving}
            onClick={() => { setSaveMode("new"); setModalOpen(true); }}
          >
            Remove fields
          </Button>
        </Space>
      </div>

      <Modal
        open={synthIdOpen}
        title={
          <Space>
            <SafetyCertificateOutlined />
            <span>Check SynthID watermark</span>
          </Space>
        }
        onCancel={() => setSynthIdOpen(false)}
        okText="Open browser & show file"
        onOk={handleSynthIdCheck}
      >
        <Text style={{ display: "block", color: "var(--secondary)", marginBottom: 12 }}>
          SynthID is an invisible watermark in the pixels. It cannot be read offline, so
          Aryber opens Google&apos;s SynthID page in your browser and shows this file in
          Finder. Drag the file into the detector (or into the Gemini app) to check it.
        </Text>
        <Alert
          type="warning"
          showIcon
          title="Uploading the file shares it with Google"
          description="Only check images you are comfortable sharing. Avoid photos of people, homes or anything private."
        />
        {synthIdError && (
          <Alert type="error" showIcon style={{ marginTop: 12 }} title={synthIdError} />
        )}
      </Modal>

      <Modal
        open={modalOpen}
        title={
          <Space>
            <DeleteOutlined style={{ color: "var(--danger)" }} />
            <span>
              Remove {selectedCount} selected propert{selectedCount !== 1 ? "ies" : "y"}
            </span>
          </Space>
        }
        onCancel={() => setModalOpen(false)}
        footer={[
          <Button key="cancel" onClick={() => setModalOpen(false)}>
            Cancel
          </Button>,
          <Button
            key="confirm"
            type="primary"
            danger={saveMode === "override"}
            loading={saving}
            onClick={handleConfirm}
          >
            {saveMode === "override" ? "Overwrite original" : "Save copy"}
          </Button>,
        ]}
        styles={{ body: { paddingTop: 12 } }}
      >
        {/* EXIF all-or-nothing warning for image files */}
        {showExifWarning && (
          <Alert
            type="warning"
            icon={<WarningOutlined />}
            showIcon
            style={{ marginBottom: 16 }}
            title="All EXIF data will be removed"
            description={
              <>
                Image EXIF is stored as a single binary block. Removing{" "}
                <strong>any EXIF property</strong> (including just ExifVersion) strips
                the <strong>entire EXIF block</strong> — camera model, GPS, date taken,
                and all other EXIF fields will also be gone. The image pixels are
                untouched.
              </>
            }
          />
        )}

        <Text style={{ display: "block", marginBottom: 14, color: "var(--secondary)" }}>
          Choose how to save the file:
        </Text>

        <Radio.Group
          value={saveMode}
          onChange={(e) => setSaveMode(e.target.value)}
          style={{ display: "flex", flexDirection: "column", gap: 14 }}
        >
          <Radio value="new">
            <div>
              <div style={{ fontWeight: 600, color: "var(--ink)" }}>Create new file</div>
              <div style={{ fontSize: 12, color: "var(--secondary)" }}>
                Saves a copy as{" "}
                <code style={{ fontSize: 11 }}>filename_cleaned.ext</code> — original
                untouched
              </div>
            </div>
          </Radio>
          <Radio value="override">
            <div>
              <div style={{ fontWeight: 600, color: "var(--ink)" }}>Overwrite original file</div>
              <div style={{ fontSize: 12, color: "var(--danger)" }}>
                Permanently modifies the source file — cannot be undone
              </div>
            </div>
          </Radio>
        </Radio.Group>
      </Modal>
    </>
  );
}
