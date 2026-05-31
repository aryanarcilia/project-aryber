import { useState } from "react";
import { Button, Space, Typography, Divider, Modal, Radio, Alert } from "antd";
import {
  DeleteOutlined,
  ClearOutlined,
  CheckSquareOutlined,
  ReloadOutlined,
  WarningOutlined,
} from "@ant-design/icons";

const { Text } = Typography;

type SaveMode = "new" | "override";

interface Props {
  totalRemovable: number;
  selectedCount: number;
  saving: boolean;
  fileType: string;
  onSelectAll: () => void;
  onClear: () => void;
  onRefetch: () => void;
  onDelete: (overwrite: boolean) => void;
}

/** True when the file is an image and at least one EXIF field (not a segment marker) is selected. */
function hasExifFieldSelected(fileType: string, selectedCount: number): boolean {
  return fileType.startsWith("Image") && selectedCount > 0;
}

export function ActionToolbar({
  totalRemovable,
  selectedCount,
  saving,
  fileType,
  onSelectAll,
  onClear,
  onRefetch,
  onDelete,
}: Props) {
  const [modalOpen, setModalOpen] = useState(false);
  const [saveMode, setSaveMode] = useState<SaveMode>("new");

  const hasSelection = selectedCount > 0;
  const showExifWarning = hasExifFieldSelected(fileType, selectedCount);

  const handleConfirm = () => {
    setModalOpen(false);
    onDelete(saveMode === "override");
  };

  return (
    <>
      <div className="action-toolbar">
        <Space size="small" align="center">
          <Text style={{ color: "#64748b", fontSize: 13, minWidth: 100 }}>
            {selectedCount} / {totalRemovable} selected
          </Text>
          <Button
            size="small"
            icon={<CheckSquareOutlined />}
            onClick={onSelectAll}
            disabled={totalRemovable === 0}
          >
            Select all
          </Button>
          <Button
            size="small"
            icon={<ClearOutlined />}
            onClick={onClear}
            disabled={selectedCount === 0}
          >
            Clear
          </Button>
        </Space>

        <Divider type="vertical" style={{ borderColor: "#2e3347", height: 24 }} />

        <Space size="small">
          <Button
            size="small"
            icon={<ReloadOutlined />}
            onClick={onRefetch}
            disabled={saving}
            title="Re-read metadata from file"
          >
            Refetch
          </Button>

          <Button
            type="primary"
            danger
            icon={<DeleteOutlined />}
            disabled={!hasSelection || saving}
            loading={saving}
            onClick={() => setModalOpen(true)}
          >
            Delete Props
          </Button>
        </Space>
      </div>

      <Modal
        open={modalOpen}
        title={
          <Space>
            <DeleteOutlined style={{ color: "#ef4444" }} />
            <span>
              Delete {selectedCount} selected propert{selectedCount !== 1 ? "ies" : "y"}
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
            danger
            icon={<DeleteOutlined />}
            loading={saving}
            onClick={handleConfirm}
          >
            Delete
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
            message="All EXIF data will be removed"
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

        <Text style={{ display: "block", marginBottom: 14, color: "#94a3b8" }}>
          Choose how to save the file:
        </Text>

        <Radio.Group
          value={saveMode}
          onChange={(e) => setSaveMode(e.target.value)}
          style={{ display: "flex", flexDirection: "column", gap: 14 }}
        >
          <Radio value="new">
            <div>
              <div style={{ fontWeight: 600, color: "#e2e8f0" }}>Create new file</div>
              <div style={{ fontSize: 12, color: "#64748b" }}>
                Saves a copy as{" "}
                <code style={{ fontSize: 11 }}>filename_cleaned.ext</code> — original
                untouched
              </div>
            </div>
          </Radio>
          <Radio value="override">
            <div>
              <div style={{ fontWeight: 600, color: "#e2e8f0" }}>Override original file</div>
              <div style={{ fontSize: 12, color: "#ef4444" }}>
                Permanently modifies the source file — cannot be undone
              </div>
            </div>
          </Radio>
        </Radio.Group>
      </Modal>
    </>
  );
}
