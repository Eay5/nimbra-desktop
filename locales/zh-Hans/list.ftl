# The message list: its header, rows, selection and empty states.

## Threads picked: the toolbar that takes the list header's place

# Every thread of the list is picked; { $n } is how many.
list-all-selected = 已选择全部 { $n } 个
# Some threads are picked; { $n } is how many.
list-selected = 已选择 { $n } 个
list-select-all = 全选
list-clear-selection = 清除选择
# Select all stops at a limit. { $count } is that number, written with its thousands separator.
list-selected-first =
    { $n ->
       *[other] 已选择前 { $count } 个对话。
    }
# The heading beside the list when several threads are picked.
list-bulk-selected =
    { $n ->
       *[other] 已选择 { $n } 个对话
    }

## Actions on picked threads, and on a row's hover buttons

list-mark-done = 标记为完成
list-move-to-inbox = 移到收件箱
list-read-or-unread = 已读或未读
list-star = 加星标
list-label = 标签
list-move-to = 移到
list-snooze = 延后
list-spam = 垃圾邮件
list-trash = 废纸篓
list-select = 选择
list-deselect = 取消选择
list-saving-to-drafts = 正在存储到草稿
# Tooltip on a draft kept on this computer whose server has not taken it yet.
list-saved-locally = 已存储在本地，等待同步
list-scheduled-to-send = 已安排发送
list-remind-if-no-reply = 如果 3 天内无回复则提醒我

## Pull to refresh

list-pull-to-refresh = 下拉以刷新
list-release-to-refresh = 松开以刷新
list-checking-for-mail = 正在收取邮件…
# Shown when a refresh has finished.
list-pull-done = 完成

## The list's header

# Filter: every thread.
list-filter-all = 全部
# Filter: unread threads only.
list-filter-unread = 未读
list-filter-needs-reply = 待回复
list-compose = 撰写
list-new-message = 新邮件

## 邮件聚合与筛查面板

list-aggregate-title = 聚合筛查
list-filter-aggregate = 聚合
list-aggregate-tab-senders = 发件人
list-aggregate-tab-domains = 域名
list-aggregate-tab-keywords = 关键词
list-aggregate-tab-rules = 已保存聚合
list-aggregate-only-unread = 仅未读
list-aggregate-has-attachment = 含附件
list-aggregate-matched = 已筛出 { $n } 封
list-aggregate-clear = 清空
list-aggregate-mark-read = 全部已读
list-aggregate-archive-all = 全部归档
list-aggregate-delete-all = 全部删除
list-aggregate-select-all = 全选
list-aggregate-deselect-all = 取消全选
list-aggregate-back = 返回
list-aggregate-ungroup = 解除聚合
list-aggregate-mode-label = 模式：
list-aggregate-mode-custom = 自定义规则
list-aggregate-mode-sender = 按发件人自动聚合
list-aggregate-mode-domain = 按域名自动聚合
list-aggregate-this-sender = 聚合该发件人的所有邮件
list-aggregate-this-domain = 聚合该域名的所有邮件
list-aggregate-added-sender = 已聚合来自 { $name } 的邮件
list-aggregate-added-domain = 已聚合来自 @{ $domain } 的邮件
list-aggregate-batch-capped = 为防止 IMAP 服务器超时限流，本次已处理前 { $limit } 封（剩余 { $rest } 封可再次点击继续）
list-aggregate-save = 存为聚合
list-aggregate-default-name = 聚合邮件
list-aggregate-empty-facets = 当前邮箱暂无可筛选项。
list-aggregate-empty-rules = 先在发件人、域名或关键词中勾选条件，再点「存为聚合」，即可在收件箱中折叠为一条。

## Empty mailboxes

# { $mailbox } is the mailbox's name, such as Inbox.
list-empty-search-title = 无结果
# { $query } is what was searched for.
list-empty-search-line = 没有与“{ $query }”匹配的内容。
list-search-for = “{ $query }”的搜索结果
list-search-count =
    { $n ->
       *[other] { $count } 个结果
    }
list-search-about =
    { $n ->
       *[other] 约 { $count } 个结果
    }
list-empty-unlisted-title = 尚未全部显示
list-empty-unlisted-line = 其余部分无法检查。请重新载入以重试。
# { $mailbox } is the mailbox's name, such as Snoozed.
list-empty-title = { $mailbox }中没有内容
list-empty-snoozed-line = 在对话上按 H 可将其暂时搁置，稍后再处理。
list-empty-scheduled-line = 你选择“稍后发送”的邮件会在这里等待发送。
list-empty-reminders-line = 按 H 并选择“如果无回复则提醒我”，无人回复时你会收到提醒。
list-empty-line = 对话会显示在这里。

## Beside the list, before a conversation is opened

# Under the mailbox's name. { $count } is { $n } written with its thousands separator.
list-idle-unread =
    { $n ->
        [0] 没有未读对话。
       *[other] { $count } 个未读对话
    }
list-idle-drafts-line = 你开始写的邮件会在这里等你发送。
# Beside the J and K keys: they move through the list.
list-idle-move = 移动
# Beside the Return key: it opens the conversation.
list-idle-open = 打开

## Inbox Zero

list-inbox-zero = 收件箱已清空。
# "Press ⌘Z to undo": the words before and after the key.
list-undo-press = 按
list-undo-after = 撤销
# The Undo key, when no other key is set for it.
list-undo-key = { -mod }Z

## The mailbox a search result is in

list-mailbox-scheduled = 已安排
list-mailbox-trash = 废纸篓
list-mailbox-spam = 垃圾邮件
list-mailbox-inbox = 收件箱
list-mailbox-drafts = 草稿
list-mailbox-sent = 已发送
list-mailbox-done = 已完成

## The list's sections

list-section-starred = 已加星标
list-section-rest = 其他所有

## Dragging threads

list-drag-other-account = 这些对话属于另一个账户。
list-drag-already-in-inbox = 已在收件箱中。
# The user, among the people a conversation names in the list ("Ana, Me").
list-me = 我

## Screen readers

list-filters-a11y = 筛选
list-row-a11y = { $sender }，{ $subject }，{ $time }
list-row-unread-a11y = 未读
list-row-starred-a11y = 已加星标
list-row-draft = 草稿
list-row-more-people-a11y =
    { $n ->
       *[other] { $sender }及另外 { $n } 人
    }
list-row-snoozed-a11y = 延后至 { $when }
list-row-reminder-a11y = 如无人回复，将于 { $when } 回来
list-row-messages-a11y =
    { $n ->
       *[other] { $n } 封邮件
    }
list-row-invite-a11y = 邀请
list-row-attachments-a11y = 附件
list-row-note-a11y = 备注：{ $note }
list-loading-a11y = 正在载入邮件
list-loading-more-a11y = 正在载入更多会话

list-duplicate-also-in = 同时位于 { $accounts }
