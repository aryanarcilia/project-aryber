import { useState } from "react";
import { ConfigProvider, Layout, Menu, Typography, theme, Tooltip } from "antd";
import {
  FileSearchOutlined,
  ClearOutlined,
  MenuFoldOutlined,
  MenuUnfoldOutlined,
} from "@ant-design/icons";
import { InspectorPage } from "./pages/InspectorPage";
import { CleanerPage } from "./pages/CleanerPage";
import type { PageKey, NavItem } from "./types";
import "./App.css";

const { Sider, Content } = Layout;
const { Text, Title } = Typography;

// ── Nav registry — add future features here ────────────────────────────────
const NAV_ITEMS: NavItem[] = [
  {
    key: "inspector",
    label: "File Metadata Inspector",
    icon: <FileSearchOutlined />,
    description: "Read and strip hidden metadata from images, video, PDF and Office files",
  },
  {
    key: "cleaner",
    label: "Project Cleaner",
    icon: <ClearOutlined />,
    description: "Scan and remove build artifacts, caches and junk from project directories",
  },
];

const PAGES: Record<PageKey, React.ReactNode> = {
  inspector: <InspectorPage />,
  cleaner: <CleanerPage />,
};

// ── App ────────────────────────────────────────────────────────────────────
export default function App() {
  const [page, setPage] = useState<PageKey>("inspector");
  const [collapsed, setCollapsed] = useState(false);

  const active = NAV_ITEMS.find((n) => n.key === page)!;

  return (
    <ConfigProvider
      theme={{
        algorithm: theme.darkAlgorithm,
        token: {
          colorBgBase: "#0f1117",
          colorBgContainer: "#1a1d27",
          colorBgElevated: "#252836",
          colorBorder: "#2e3347",
          colorPrimary: "#3b82f6",
          borderRadius: 8,
          fontFamily:
            '-apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif',
        },
        components: {
          Layout: { siderBg: "#13151f", bodyBg: "#0f1117" },
          Menu: { darkItemBg: "#13151f", darkSubMenuItemBg: "#13151f" },
        },
      }}
    >
      <Layout style={{ minHeight: "100vh" }}>

        {/* ── Sidebar ───────────────────────────────────────── */}
        <Sider
          collapsible
          collapsed={collapsed}
          trigger={null}
          width={220}
          collapsedWidth={60}
          style={{ borderRight: "1px solid #2e3347" }}
        >
          {/* Brand */}
          <div className="sidebar__brand">
            <img className="sidebar__logo" src="/aryber-icon.svg" alt="" />
            {!collapsed && (
              <div className="sidebar__brand-text">
                <Title level={5} style={{ margin: 0, color: "#e2e8f0", lineHeight: 1.2 }}>
                  Aryber
                </Title>
                <Text style={{ color: "#4a5568", fontSize: 10, letterSpacing: "0.04em" }}>
                  FILE TOOLS
                </Text>
              </div>
            )}
          </div>

          {/* Nav */}
          <Menu
            mode="inline"
            theme="dark"
            selectedKeys={[page]}
            onClick={({ key }) => setPage(key as PageKey)}
            style={{ borderRight: 0, marginTop: 8 }}
            items={NAV_ITEMS.map((item) => ({
              key: item.key,
              icon: collapsed ? (
                <Tooltip title={item.label} placement="right">
                  <span>{item.icon}</span>
                </Tooltip>
              ) : (
                item.icon
              ),
              label: collapsed ? null : item.label,
            }))}
          />

          {/* Collapse toggle */}
          <div
            className="sidebar__collapse-btn"
            onClick={() => setCollapsed((c) => !c)}
          >
            {collapsed ? (
              <MenuUnfoldOutlined style={{ color: "#4a5568" }} />
            ) : (
              <MenuFoldOutlined style={{ color: "#4a5568" }} />
            )}
          </div>
        </Sider>

        {/* ── Main ──────────────────────────────────────────── */}
        <Layout>
          {/* Page header */}
          <div className="page-header">
            <div className="page-header__title">
              <span className="page-header__icon">{active.icon}</span>
              <div>
                <Title level={5} style={{ margin: 0, color: "#e2e8f0" }}>
                  {active.label}
                </Title>
                <Text style={{ color: "#4a5568", fontSize: 12 }}>
                  {active.description}
                </Text>
              </div>
            </div>
          </div>

          {/* Page content */}
          <Content className="page-content">
            {PAGES[page]}
          </Content>
        </Layout>

      </Layout>
    </ConfigProvider>
  );
}
