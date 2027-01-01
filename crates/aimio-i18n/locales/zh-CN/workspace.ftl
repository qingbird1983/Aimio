## Sidebar, gallery, outline, file operations and empty states.

workspace-add-folder = 添加文件夹
workspace-settings = 设置
workspace-toggle-sidebar = 收起 / 展开侧栏
nav-home = 回到主页
nav-back = 后退
nav-forward = 前进
workspace-scan-truncated = （已截断）
workspace-gallery-empty = 此文件夹没有 Markdown 文档
workspace-gallery-item-count = { $count } 项
workspace-status-words = 字数 { $count }
workspace-status-lines = 行数 { $count }
workspace-empty-title = 尚未打开文档
workspace-empty-hint-open = 用 `aimio <文档.md>` 打开一个 Markdown 文件。
workspace-empty-hint-samples = 没有现成文档时，先运行 `cargo xtask samples` 生成样例。
workspace-error-hint-encoding = 请确认路径存在，且文件是 UTF-8 编码的文本。
workspace-refresh = 刷新
workspace-new-document = 新建文档
workspace-new-file = 新建文件
workspace-new-folder = 新建文件夹
workspace-copy-dir-path = 复制当前目录路径
workspace-open-in-explorer = 从资源管理器打开
workspace-collapse-all = 折叠所有目录
workspace-reveal = 在文件资源管理器中显示
workspace-copy-path = 复制路径
workspace-remove-workspace = 从侧栏移除
workspace-rename = 重命名
workspace-duplicate = 创建副本
workspace-move-to = 移动到…
workspace-delete = 删除
workspace-cancel = 取消
workspace-rename-placeholder = 文件名
workspace-rename-empty = 名称不能为空。
workspace-rename-invalid = 名称不能包含 < > : " / \\ | ? *，也不能以空格或点结尾。
workspace-rename-exists = 同名文件或文件夹已存在。
workspace-rename-failed = 重命名失败：{ $error }
workspace-delete-description = 将「{ $name }」移入{ common-trash }？
workspace-delete-folder-description = 将「{ $name }」及其中的所有文件移入{ common-trash }？
workspace-delete-confirm = 移入{ common-trash }
workspace-delete-unsaved-warning = 当前文档「{ $name }」有未保存的改动，删除后将一并丢失（回收站里只有已保存的版本）。
workspace-delete-failed = 删除失败：{ $error }
workspace-move-failed = 移动失败：{ $error }
workspace-move-exists = 目标目录已有同名文件或文件夹。
workspace-move-cross-device = 暂不支持跨盘移动，请先复制到目标盘。
workspace-new-failed = 新建失败：{ $error }
workspace-duplicate-failed = 创建副本失败：{ $error }
workspace-path-copied = 路径已复制。
workspace-wikilink-missing = 未找到：{ $target }
workspace-deleted-to-trash = 已移入{ common-trash }。
workspace-untitled-document = 未命名
workspace-new-folder-default = 新建文件夹
workspace-duplicate-suffix = 副本
workspace-new = 新建
workspace-tooltip-outline-close = 收起目录
workspace-tooltip-outline-flip = 切换目录左右位置
sidebar-section-home = 主页
sidebar-section-library = 资料库
sidebar-library-empty = 还没有添加工作区
home-app-version = 版本 { $version }
home-start-title = 开始
home-quick-open = 快速打开…
home-recent-title = 最近
home-recent-clear = 清空
home-recent-empty = 还没有最近打开的文档或工作区
menu-quick-open = 快速打开
quick-open-placeholder = 搜索文档与工作区…
quick-open-recent = 最近
quick-open-empty = 没有匹配的文档或工作区
quick-open-no-workspaces = 还没有可搜索的文档。先在侧栏「资料库」行尾 + 添加文件夹
quick-open-footer = ↑↓ 选择 · Enter 打开 · Esc 关闭
quick-open-limit = 仅显示前 50 条，继续输入缩小范围

## Display format filter (Q-156).
sidebar-library-formats-empty = 未选择显示格式 · 去设置勾选
workspace-gallery-formats-empty = 未选择显示格式
workspace-gallery-formats-empty-action = 去设置勾选

## Gallery view switch and sorting (Phase-16).
workspace-gallery-display = 显示
workspace-gallery-section-view = 视图
workspace-gallery-view-grid = 宫格
workspace-gallery-view-list = 列表
workspace-gallery-section-sort = 排序
workspace-gallery-sort-title = 标题
workspace-gallery-sort-created = 创建时间
workspace-gallery-sort-modified = 最近修改时间
workspace-gallery-sort-accessed = 最近访问时间
workspace-gallery-col-modified = 修改时间
workspace-gallery-col-created = 创建时间
workspace-gallery-col-accessed = 最近访问
workspace-gallery-sort-asc = 升序
workspace-gallery-sort-desc = 降序
workspace-gallery-folders-first = 文件夹优先
workspace-gallery-this-folder = 仅此文件夹
workspace-gallery-follow-global = 跟随全局

# 资料库根视图（Q-187）
gallery-roots-empty = 资料库还没有工作区，点击侧栏「资料库」行尾 + 添加。

# 定位到侧栏（Q-188）
workspace-reveal-sidebar = 在侧栏中显示
