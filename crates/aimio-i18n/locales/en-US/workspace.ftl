## Sidebar, gallery, outline, file operations and empty states.

workspace-add-folder = Add folder
workspace-settings = Settings
workspace-toggle-sidebar = Collapse / expand sidebar
nav-home = Go home
nav-back = Back
nav-forward = Forward
workspace-scan-truncated =  (truncated)
workspace-gallery-empty = No Markdown documents in this folder
workspace-gallery-item-count = { $count ->
    [one] { $count } item
   *[other] { $count } items
}
workspace-status-words = Words { $count }
workspace-status-lines = Lines { $count }
workspace-empty-title = No document open
workspace-empty-hint-open = Open a Markdown file with `aimio <doc.md>`.
workspace-empty-hint-samples = No document at hand? Run `cargo xtask samples` to generate samples.
workspace-error-hint-encoding = Check that the path exists and the file is UTF-8 encoded text.
workspace-refresh = Refresh
workspace-new-document = New Document
workspace-new-file = New File
workspace-new-folder = New Folder
workspace-copy-dir-path = Copy Folder Path
workspace-open-in-explorer = Open in File Explorer
workspace-collapse-all = Collapse All Folders
workspace-reveal = Show in File Explorer
workspace-copy-path = Copy Path
workspace-remove-workspace = Remove from Sidebar
workspace-rename = Rename
workspace-duplicate = Duplicate
workspace-move-to = Move to…
workspace-delete = Delete
workspace-cancel = Cancel
workspace-rename-placeholder = File name
workspace-rename-empty = The name cannot be empty.
workspace-rename-invalid = A name cannot contain < > : " / \\ | ? * or end with a space or a dot.
workspace-rename-exists = A file or folder with that name already exists.
workspace-rename-failed = Rename failed: { $error }
workspace-delete-description = Move “{ $name }” to the { common-trash }?
workspace-delete-folder-description = Move “{ $name }” and everything in it to the { common-trash }?
workspace-delete-confirm = Move to { common-trash }
workspace-delete-unsaved-warning = The open document “{$name}” has unsaved changes that will be lost (the { common-trash } only holds the saved version).
workspace-delete-failed = Delete failed: { $error }
workspace-move-failed = Move failed: { $error }
workspace-move-exists = The target folder already has an item with that name.
workspace-move-cross-device = Moving across drives is not supported yet; copy it to the other drive first.
workspace-new-failed = Could not create: { $error }
workspace-duplicate-failed = Could not duplicate: { $error }
workspace-path-copied = Path copied.
workspace-wikilink-missing = Not found: { $target }
workspace-deleted-to-trash = Moved to the { common-trash }.
workspace-untitled-document = Untitled
workspace-new-folder-default = New Folder
workspace-duplicate-suffix = Copy
workspace-new = New
workspace-tooltip-outline-close = Hide Contents
workspace-tooltip-outline-flip = Move Contents to the Other Side
sidebar-section-home = Home
sidebar-section-library = Library
sidebar-library-empty = No workspaces yet
home-app-version = Version { $version }
home-start-title = Start
home-quick-open = Quick open…
home-recent-title = Recent
home-recent-clear = Clear
home-recent-empty = No recent documents or workspaces yet
menu-quick-open = Quick open
quick-open-placeholder = Search documents and workspaces…
quick-open-recent = Recent
quick-open-empty = No matching documents or workspaces
quick-open-no-workspaces = No documents to search yet. Add a folder with + on the Library row.
quick-open-footer = ↑↓ Select · Enter Open · Esc Close
quick-open-limit = Showing the first 50 matches; keep typing to narrow down

## Display format filter (Q-156).
sidebar-library-formats-empty = No display formats selected · Open Settings
workspace-gallery-formats-empty = No display formats selected
workspace-gallery-formats-empty-action = Open Settings

## Gallery view switch and sorting (Phase-16).
workspace-gallery-display = Display
workspace-gallery-section-view = View
workspace-gallery-view-grid = Grid
workspace-gallery-view-list = List
workspace-gallery-section-sort = Sort
workspace-gallery-sort-title = Title
workspace-gallery-sort-created = Created
workspace-gallery-sort-modified = Date Modified
workspace-gallery-sort-accessed = Last Accessed
workspace-gallery-col-modified = Modified
workspace-gallery-col-created = Created
workspace-gallery-col-accessed = Accessed
workspace-gallery-sort-asc = Ascending
workspace-gallery-sort-desc = Descending
workspace-gallery-folders-first = Folders first
workspace-gallery-this-folder = This folder only
workspace-gallery-follow-global = Follow global

# Library roots view (Q-187)
gallery-roots-empty = No workspaces yet. Add one via the + on the Library sidebar row.

# Reveal in sidebar (Q-188)
workspace-reveal-sidebar = Reveal in sidebar
