#!/usr/bin/env bash
# edit.sh — img-editor 一键开发 / 打包脚本
#
# 用法:
#   ./edit.sh dev       启动开发模式 (Tauri dev + Vite @ http://localhost:1420)
#   ./edit.sh release   构建并打包 Release 版本 (产物: .dmg / .app)
#   ./edit.sh help      显示帮助
#
# 说明:
#   - 自动检测并安装前端依赖 (node_modules 不存在时执行 npm ci)
#   - 自动检查 Node / Rust / Xcode CLI Tools 等前置依赖
#   - 不添加项目未配置的 lint / test 步骤,完全沿用 package.json 现有脚本

set -euo pipefail

# ---------------------------------------------------------------------------
# 定位项目根(脚本所在目录)
# ---------------------------------------------------------------------------
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$SCRIPT_DIR"

# ---------------------------------------------------------------------------
# 颜色输出(非 TTY 时自动禁用)
# ---------------------------------------------------------------------------
if [[ -t 1 ]]; then
  C_RED=$'\033[0;31m'; C_GREEN=$'\033[0;32m'; C_YELLOW=$'\033[0;33m'
  C_BLUE=$'\033[0;34m'; C_BOLD=$'\033[1m'; C_RESET=$'\033[0m'
else
  C_RED=""; C_GREEN=""; C_YELLOW=""; C_BLUE=""; C_BOLD=""; C_RESET=""
fi

# ---------------------------------------------------------------------------
# 日志工具
# ---------------------------------------------------------------------------
log_info()  { printf "%s==>%s %s\n" "$C_BLUE"   "$C_RESET" "$*"; }
log_ok()    { printf "%s✓%s %s\n"   "$C_GREEN"  "$C_RESET" "$*"; }
log_warn()  { printf "%s!%s %s\n"   "$C_YELLOW" "$C_RESET" "$*"; }
log_err()   { printf "%s✗%s %s\n"   "$C_RED"    "$C_RESET" "$*" >&2; }
die()       { log_err "$*"; exit 1; }

# ---------------------------------------------------------------------------
# 环境检查
# ---------------------------------------------------------------------------
check_cmd() {
  local cmd="$1" hint="$2"
  if ! command -v "$cmd" >/dev/null 2>&1; then
    die "缺少依赖: '$cmd'。$hint"
  fi
}

check_node() {
  check_cmd node "请安装 Node.js >= 18 (https://nodejs.org/)"
  check_cmd npm  "请安装 npm (随 Node.js 一同安装)"
  local major
  major=$(node -p 'process.versions.node.split(".")[0]' 2>/dev/null || echo 0)
  if (( major < 18 )); then
    die "Node.js 版本过低 (当前 $(node -v),需要 >= 18)"
  fi
  log_ok "Node $(node -v) / npm $(npm -v)"
}

check_rust() {
  check_cmd cargo "请安装 Rust 工具链: https://www.rust-lang.org/tools/install"
  check_cmd rustc "请安装 Rust 工具链 (rustup)"
  log_ok "Rust $(rustc --version)"
}

check_platform() {
  local os
  os="$(uname -s)"
  case "$os" in
    Darwin)
      log_ok "平台: macOS ($(uname -m))"
      # Tauri 在 macOS 上链接需要 Xcode Command Line Tools
      if ! xcode-select -p >/dev/null 2>&1; then
        die "缺少 Xcode Command Line Tools。请运行: xcode-select --install"
      fi
      log_ok "Xcode Command Line Tools 已安装"
      ;;
    Linux)
      log_warn "平台: Linux — Tauri 需要 webkit2gtk 等系统依赖,详见 https://tauri.app/start/prerequisites/"
      ;;
    *)
      die "不支持的平台: $os (本脚本仅支持 macOS / Linux)"
      ;;
  esac
}

# ---------------------------------------------------------------------------
# 依赖安装
# ---------------------------------------------------------------------------
install_js_deps() {
  if [[ ! -d node_modules ]]; then
    log_info "安装前端依赖 (npm ci)..."
    npm ci
    log_ok "前端依赖安装完成"
  else
    log_ok "node_modules 已存在,跳过安装 (如需重装: rm -rf node_modules && ./edit.sh dev)"
  fi
}

# ---------------------------------------------------------------------------
# 命令实现
# ---------------------------------------------------------------------------
cmd_dev() {
  log_info "${C_BOLD}启动开发模式${C_RESET} (Tauri dev + Vite @ http://localhost:1420)"
  check_platform
  check_node
  check_rust
  install_js_deps

  log_info "执行: npm run tauri dev"
  log_info "提示: Vite 固定端口 1420 (strictPort),首次 Rust 编译可能较慢..."
  npm run tauri dev
}

cmd_release() {
  log_info "${C_BOLD}构建 Release 版本${C_RESET} (tsc 类型检查 + Vite build + Tauri bundle)"
  check_platform
  check_node
  check_rust
  install_js_deps

  log_info "执行: npm run tauri build"
  log_info "提示: Release 编译含优化,首次耗时较长;后续增量编译会快很多..."
  npm run tauri build

  # 报告产物位置
  local bundle_dir="$SCRIPT_DIR/src-tauri/target/release/bundle"
  if [[ -d "$bundle_dir" ]]; then
    log_ok "构建完成,产物位于:"
    find "$bundle_dir" -maxdepth 3 -type f \
      \( -name "*.dmg" -o -name "*.app" -o -name "*.deb" \
         -o -name "*.AppImage" -o -name "*.msi" -o -name "*.exe" \) \
      -print 2>/dev/null | while IFS= read -r f; do
        printf "    %s%s%s\n" "$C_GREEN" "$f" "$C_RESET"
      done
    printf "    %s(可执行文件)%s src-tauri/target/release/img-editor\n" "$C_GREEN" "$C_RESET"
  else
    log_warn "未找到 bundle 目录: $bundle_dir (请检查上方构建日志)"
  fi
}

usage() {
  cat <<EOF
${C_BOLD}img-editor 一键脚本${C_RESET}

${C_BOLD}用法:${C_RESET}
  ./edit.sh <command>

${C_BOLD}命令:${C_RESET}
  ${C_GREEN}dev${C_RESET}       启动开发模式 (Tauri dev + Vite,热重载,端口 1420)
  ${C_GREEN}release${C_RESET}   构建并打包 Release 版本 (产物: .dmg / .app)
  ${C_GREEN}help${C_RESET}      显示此帮助信息

${C_BOLD}示例:${C_RESET}
  ./edit.sh dev          # 一键进入开发
  ./edit.sh release      # 一键打包发布

${C_BOLD}前置依赖:${C_RESET}
  - Node.js >= 18   (https://nodejs.org/)
  - Rust toolchain  (https://www.rust-lang.org/tools/install)
  - macOS: Xcode Command Line Tools (xcode-select --install)

${C_BOLD}说明:${C_RESET}
  首次运行会自动检测并安装前端依赖 (npm ci)。
  Tauri 会自动调用 Vite (dev: 端口 1420; build: 前端产物输出到 dist/)。
  本脚本不引入项目未配置的 lint / test 步骤。
EOF
}

# ---------------------------------------------------------------------------
# 入口 / 参数解析
# ---------------------------------------------------------------------------
main() {
  local cmd="${1:-}"
  case "$cmd" in
    dev)              cmd_dev ;;
    release|build)    cmd_release ;;
    ""|-h|--help|help) usage ;;
    *)
      die "未知命令: '$cmd' (可用: dev | release | help)。运行 ./edit.sh help 查看帮助。"
      ;;
  esac
}

main "$@"
