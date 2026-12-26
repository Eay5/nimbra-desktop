# The main window: its mailboxes, the screens shown while signed out or loading, and the
# sheets that ask before something permanent.

# The button beside Dismiss on a Send later notice: opens Scheduled.
app-notice-view = View
app-cancel = Cancel
app-settings-window = Settings

## Where Nimbra keeps sign-ins and mail on this computer.

app-keychain-refused = Nimbra could not read your sign-in from { -secrets }. Nothing was deleted and you are still signed in. Try again, and allow access if { $os ->
        [linux] your desktop
       *[other] { -os }
    } asks.
app-keychain-waiting = { $os ->
        [linux] Your desktop
       *[other] { -os }
    } may be asking for your password or for permission, perhaps behind another window. Nimbra carries on as soon as it has an answer.
app-store-unavailable = Nimbra could not open what it keeps on this { -device }. Nothing was deleted. Allow { $os ->
        [macos] Keychain
        [windows] Credential Manager
       *[linux] keyring
    } access and reopen Nimbra.
app-keyring-unavailable = Nimbra can’t keep or read your sign-in: the keyring didn’t start. Install or start one that offers the Secret Service, such as GNOME Keyring, KWallet or KeePassXC, then try again.

## Mailbox names, as titles.

app-view-all-inboxes = All inboxes
app-view-inbox = Inbox
app-view-primary = People
app-view-updates = Notifications
app-view-promotions = Newsletters
app-view-social = Social
# The inbox categories' second part in their Important & Other style: the inbox's mail outside Important.
app-view-other = Other
app-view-starred = Starred
app-view-snoozed = Snoozed
app-view-reminders = Reminders
app-view-scheduled = Scheduled
app-view-drafts = Drafts
app-view-sent = Sent
app-view-done = Done
app-view-all-mail = All Mail
# A shared mailbox's archive folder.
app-view-archive = Archive
app-view-important = Important
app-view-spam = Spam
app-view-trash = Trash
app-view-search = Search
# A label whose name is not known yet.
app-view-label = Label

## Search fields.

app-search-placeholder = Search mail
app-finder-placeholder = Search mail, people and subjects
app-palette-placeholder = Type a command, a mailbox or words to search
app-label-name = Label name

## Notices.

app-list-changed = The list changed meanwhile, so nothing was done.
# { $whose } is the account’s address.
app-other-sign-in-expired = The sign-in for { $whose } expired. Switch to it to connect again.
app-another-sign-in-expired = The sign-in for another account expired. Switch to it to connect again.
# Windows: a portable copy on a drive with no access lists (FAT, exFAT), shown once.
app-portable-unguarded = Nimbra couldn’t keep its folders on this drive private to you. Other people who use this PC can open and change them.
app-microsoft-expired = Your Microsoft sign-in expired. Sign in again to continue.
app-password-refused = The server stopped taking this account’s password. Sign in again to continue.
app-token-refused = The server stopped taking this account’s API token. Sign in again to continue.
app-google-expired = Your Google sign-in expired. Connect again to continue.

## Asking before deleting for good.

# { $n } is how many conversations.
app-delete-forever-title = { $n ->
        [one] Delete forever?
       *[other] Delete { $n } forever?
    }
app-delete-forever-body = They are deleted from the server for good. This can’t be undone.
app-delete-forever = Delete forever
# An assistant (Claude, Cursor…) connects to Nimbra for the first time. { $name } is the app.
app-allow-assistant-title = Allow { $name }?
app-allow-assistant-body = { $name } wants to use Nimbra’s assistant tools. It can only reach the accounts you turn on in Settings › Assistants MCP, and Nimbra asks you before anything is sent. Mail it reads goes to that assistant’s provider.
app-allow-assistant = Allow
# An assistant asks to send a draft it wrote. { $name } is the assistant, { $account } the address.
app-assistant-send-title = Send for { $name }?
app-assistant-send-body = { $name } wrote this message from { $account }. Send it as it is, or edit it first. You can still undo for a few seconds after sending.
app-assistant-send = Send
app-assistant-edit = Edit
app-assistant-send-new = new
app-assistant-send-from = From
app-assistant-send-to = To
app-assistant-send-cc = Cc
app-assistant-send-bcc = Bcc
app-assistant-send-subject = Subject
app-assistant-send-files = Files
app-assistant-sending = Sending for { $name }…
app-assistant-unsent = Not sent. The draft is still in Drafts.
app-full-access-title = One more permission
app-full-access-body = Deleting permanently needs Google’s full mail access, which Nimbra does not ask for until it is needed. Google opens in your browser to allow it; nothing is deleted until you do.
app-full-access-continue = Continue in browser
# { $bin } is "spam" or "trash".
app-empty-bin-title = { $bin ->
        [spam] Empty Spam?
       *[trash] Empty Trash?
    }
# { $n } is how many accounts it is emptied in.
app-empty-bin-body = { $bin ->
        [spam] { $n ->
            [one] Everything in Spam is deleted from the server for good. This can’t be undone.
           *[other] Everything in Spam is deleted from the server for good, in all { $n } accounts. This can’t be undone.
        }
       *[trash] { $n ->
            [one] Everything in Trash is deleted from the server for good. This can’t be undone.
           *[other] Everything in Trash is deleted from the server for good, in all { $n } accounts. This can’t be undone.
        }
    }
app-empty-bin = { $bin ->
        [spam] Empty Spam
       *[trash] Empty Trash
    }
# { $name } is the label’s or folder’s name.
app-delete-label-title = Delete “{ $name }”?
app-delete-folder-body = It is a folder on this account's server: it is deleted with the mail in it.
app-delete-label-body = The label is removed from Gmail. The mail it was on stays where it is.
app-delete-label-keep-mail-body = Only the label is removed. Associated emails will be kept (IMAP folder emails are moved back to Inbox).
app-delete-label-with-mail-body = Both the label and all emails under it will be moved to Trash and removed.
app-delete-label-also-mail = Also delete emails under this label

## Schedule, Countdowns & Chinese Lunar Calendar

sidebar-todo = Schedule
rail-mail = Mail
rail-recent = Recent
rail-attachments = Files
rail-contacts = Contacts
rail-rules = Rules
rail-settings = Settings
rail-settings-a11y = Workspace settings
todo-month-title = { $year }-{ $month }
todo-today = Today
todo-new = New
todo-add-btn = Add
todo-categories-title = Categories
todo-cat-default = Default
todo-cat-work = Work
todo-cat-life = Life
todo-cat-countdown = Countdowns
todo-cat-holidays = Holidays
todo-right-subtitle = Schedule
todo-input-placeholder = Type title, press Enter or click Add…
todo-repeat-yearly = Repeat yearly (birthday / anniversary)
todo-yearly-tag = Yearly
todo-upcoming-title = Upcoming Countdowns
todo-upcoming-empty = No countdowns yet
todo-countdown-today = Today
todo-countdown-in = In { $n }d
todo-countdown-ago = { $n }d ago
todo-add-from-mail = Add to today’s Schedule
todo-added-from-mail = Added “{ $title }” to today’s Schedule

## Attachments Center, Contacts Hub, Rules, Templates, Pinning & Recent

att-hub-title = Attachments
att-hub-count = { $n } items
att-search-placeholder = Search filename, sender, or subject…
att-cat-all = All
att-cat-doc = Docs
att-cat-sheet = Sheets
att-cat-image = Images
att-cat-archive = Archives
att-hub-empty = No matching attachments in current list
att-hub-unloaded = Pending
att-hub-open-mail = Open mail
att-hub-download = Download & reveal
att-hub-open-file = Open file

contacts-hub-title = Contacts
contacts-vip-add = Mark VIP
contacts-vip-remove = Unmark VIP
contacts-vip-added = Marked as VIP contact
contacts-vip-removed = Removed VIP mark
contacts-search-placeholder = Search name, email, or domain…
contacts-hub-threads = { $n } threads
contacts-hub-attachments = { $n } with files
contacts-hub-compose = Compose
contacts-hub-history = Conversation history
contacts-hub-empty = No contacts found yet

rules-tab-rules = Auto Rules
rules-tab-templates = Templates
rules-run-now = Run rules now (max 100)
rules-run-none-enabled = No enabled rules
rules-run-zero = No messages matched any enabled rule
rules-run-done = Applied rules to { $n } messages
rules-run-auto-done = Auto-organized { $n } new messages by rules
rules-run-capped = Applied to { $done } ({ $rest } remaining; run again shortly)
rules-new-title = New rule
rules-name-placeholder = Rule name (optional)
rules-sender-placeholder = Sender email or @domain (optional)
rules-subject-placeholder = Subject / snippet keyword (optional)
rules-action-read = Mark read
rules-action-archive = Archive
rules-action-star = Star
rules-action-move = Move to folder
rules-action-trash = Move to Trash
rules-target-label-hint = Target folder / label:
rules-no-labels = No folders or labels available for this account
rules-add-btn = Add rule
rules-quick-create-from-mail = Create rule for sender
backup-export-btn = Export
backup-import-btn = Import
backup-import-prompt = Choose a Nimbra workspace backup file (JSON)
backup-export-ok = Exported rules, templates, VIPs & schedule backup
backup-export-err = Export failed: { $err }
backup-import-ok = Restored rules, templates, VIPs & schedule backup
backup-import-err = Import failed: { $err }
rules-empty = No rules yet. Enabled rules auto-run on new unread mail, or run now above.

tpl-new-title = New template / quick phrase
tpl-name-placeholder = Template name
tpl-body-placeholder = Template body (use \n for newlines, or import multi-line text from clipboard)…
tpl-add-btn = Add template
tpl-import-clipboard = Import from clipboard
tpl-clipboard-empty = Clipboard is empty
tpl-save-from-compose = Save draft
tpl-saved-from-compose = Saved current draft body as a template
tpl-default-name = Quick template
tpl-empty = No templates yet
tpl-picker-btn = Insert template
tpl-picker-title = Templates

pin-action-pin = Pin to top
pin-action-unpin = Unpin
pin-notice-pinned = Thread pinned to top
pin-notice-unpinned = Thread unpinned
recent-filter-pill = Recent
hub-truncated-hint = Showing first { $shown } of { $total }; search to narrow down
# A label of Proton Mail, through Proton Mail Bridge (not one of its folders).
app-delete-proton-label-body = The label is removed from Proton Mail. The mail it was on stays where it is.
# A folder of Proton Mail, through Proton Mail Bridge: its mail stays in Proton's All Mail.
app-delete-proton-folder-body = The folder is removed from Proton Mail. The mail in it stays in All Mail.
# A tag of an IMAP account (a keyword on its messages).
app-delete-tag-body = The tag is removed from the mail on your mail server. The mail stays where it is.
app-delete-folder = Delete folder
app-delete-label = Delete label
app-delete-tag = Delete tag
# { $n } is how many accounts have the label.
app-delete-every-label-body = { $n ->
        [one] It is removed from this account:
       *[other] { $n } accounts have it. Pick the ones to remove it from:
    }

## The screen shown in place of the mail while signed out, signing in or loading.

app-status-sign-in-again = Sign in again
app-status-sign-in = Sign in
app-status-microsoft-ended = Microsoft ended this account’s sign-in. Nimbra opens Microsoft in your browser to sign in again.
app-status-waiting-microsoft = Waiting for Microsoft
app-status-waiting-google = Waiting for Google
app-status-finish-in-browser = Finish signing in in your browser, then come back here.
app-status-google-app-password = Google stopped taking this account’s app password. Sign in again with a new one.
app-status-jmap-password = The server stopped taking this account’s password. Sign in again, or use an app password or API key if the server makes them.
app-status-jmap-token = The server stopped taking this account’s API token. Sign in again with a new one.
app-status-own-servers = The mail server stopped taking this account’s password. Sign in again, or use an app password if the account has two-step sign-in.
app-status-connect = Connect your inbox
app-status-first-gmail = Add Gmail with an app password from your Google Account, or any other address. Your mail stays on this { -device }, encrypted.
app-status-add-gmail = Add Gmail
app-status-google = Nimbra opens Google in your browser to sign in. It can read and archive your mail, and send what you write. Deleting mail forever asks Google for your permission first.
app-status-connect-gmail = Connect Gmail
app-status-failed = Something went wrong
app-status-try-again = Try again
app-status-waiting-secrets = { $os ->
        [macos] Waiting for the Keychain
        [windows] Waiting for Credential Manager
       *[linux] Waiting for the keyring
    }
app-status-fetching = Fetching your inbox
app-status-few-seconds = This takes a few seconds.
app-welcome-private = Nimbra signs in with your provider. Your mail stays on this { -device }, encrypted.
app-status-other-address = Use another address
app-google-before = Signed in with Google before?
app-use-google-sign-in = Use Google sign-in
app-google-stuck = Stuck on Google’s page?
app-use-app-password = Use an app password

## Checking for mail, and its notifications.

# The sample notification posted to check notifications work (NIMBRA_NOTIFY_TEST).
app-mailbox-notify-test = Notifications are working.
# A notification for the new mail beyond the few shown one by one.
app-mailbox-more-new = { $n ->
        [one] { $n } more new message
       *[other] { $n } more new messages
    }
# Notification titles for a snoozed conversation coming back.
app-mailbox-no-reply-yet = No reply yet
app-mailbox-back-from-snooze = Back from snooze
# An account whose server has stopped answering, or several ("Work, Home +1"); { $time }
# is when it last answered: "9:41 PM", with the date when not today.
app-mailbox-last-updated = { $account }: last updated { $time }
# The same, when it has not answered since Nimbra started.
app-mailbox-not-checked = { $account }: could not be checked for new mail
# { $error } is what went wrong, as the engine or server said it.
app-mailbox-draft-not-deleted = The draft was not deleted: { $error }
app-mailbox-account-offline = That account is offline. The change is made when it is back.

## Settings › Diagnostics › Email to support.

app-diagnostics-no-account = Add an account to send mail from, or copy the report instead.
app-diagnostics-composing = Finish or close the message you are writing, then try again.
app-diagnostics-not-opened = The message could not be opened. Copy the report instead.
# The start of the message to support, above the attached report. The blank lines are
# where the user writes.
app-diagnostics-body =
    What happened, and what were you doing?{"\u000A"}{"\u000A"}{"\u000A"}The diagnostics report is attached. It holds no mail, addresses or passwords.

## Settings › Privacy › Apple Contacts (macOS only), the line under its switch.

app-contacts-about = Suggests addresses, finds people in search and shows their photos, from the contacts on this Mac. Nothing is sent anywhere.
app-contacts-restricted = Apple Contacts is not available on this Mac.
app-contacts-denied = Nimbra is not allowed to read your contacts. You can allow it in System Settings.
app-contacts-not-asked = Nimbra needs your permission to read your contacts.
app-contacts-waiting = Waiting for macOS to ask you for access.
app-contacts-not-read = Your contacts could not be read.
app-contacts-reading = Reading your contacts.
# { $n } is the count, for the plural; { $count } is the same count as shown ("1,204").
app-contacts-count = { $n ->
        [0] No contacts with an email address on this Mac.
        [one] { $count } contact with an email address.
       *[other] { $count } contacts with an email address.
    }

## Settings › Privacy, the hint under “Keep mail on this { -device } for”: how far the mail kept is filled in.

# { $date } is a month and year ("March 2025").
app-kept-through = Kept through { $date }
# { $n } is the count, for the plural; { $count } is the same count as shown ("4,120").
app-kept-filling = { $n ->
        [one] Counting mail: { $count } conversation so far
       *[other] Counting mail: { $count } conversations so far
    }
# With conversations off, after the conversations: their messages one by one, listed
# before they download. { $n } is the count, for the plural; { $count } is the same
# count as shown ("12,350").
app-kept-listing-messages = { $n ->
        [one] Listing messages: { $count } message so far
       *[other] Listing messages: { $count } messages so far
    }
# After the conversations, their messages: how many conversations still wait for theirs.
# { $n } is the count, for the plural; { $count } is the same count as shown ("1,250").
app-kept-downloading = { $n ->
        [one] Downloading mail: { $count } conversation left
       *[other] Downloading mail: { $count } conversations left
    }
# Under the bar while the download waits: why. Also above Settings in the sidebar.
app-kept-paused-offline = You’re offline
app-kept-paused-signed-out = Signed out. Sign in again to continue
app-kept-paused-slow-down = The server asked to slow down
app-kept-paused-no-answer = The server isn’t responding
# Gmail limits how much an account downloads a day: Nimbra waits for room again.
app-kept-paused-daily-limit = Daily download limit reached
# One of those, and when it tries again today. { $why } is one of them; { $time } is a
# time of day ("12:10 PM").
app-kept-paused-retry = { $why }. Retrying at { $time }
# The same when it tries again on another day. { $when } is a day and time, like
# "tomorrow at 12:10 PM" or "Tue 12:10 PM".
app-kept-paused-retry-day = { $why }. Retrying { $when }

## Where saved attachments go.

# The Downloads folder, by the name the system shows it with.
app-downloads = Downloads

## The loading screen, while the first load waits for the server.

app-loading-slow = The mail server is taking a while to answer: a large mailbox can take some minutes the first time. Nimbra keeps trying by itself; nothing is needed from you.
app-loading-rate-limited = The mail service asked Nimbra to slow down for a moment. It keeps trying by itself; nothing is needed from you.

# The card at the bottom of the window while an account's mail service holds it back for
# asking too much (Gmail's bandwidth limit). { $account } is its address.
app-cooldown-card = Sync paused for { $account }: mail service limit reached
# Beside it: when it is checked again. { $time } is minutes and seconds ("4:07").
app-cooldown-left = Retrying in { $time }
# The same, once the wait is over and it is being checked.
app-cooldown-now = Retrying…
# The notification when that starts.
app-cooldown-title = Sync paused
app-cooldown-body = { $account } reached its mail service's limit. Nimbra retries by itself in { $time }.

## For screen readers: the main window's panes.

# The list of conversations beside the sidebar.
app-list-a11y = Conversations
# The system's Open or Save window did not appear. { $error } is what the system said.
app-file-window-failed = Could not open the file window: { $error }
