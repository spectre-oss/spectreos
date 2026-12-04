#define POLKIT_AGENT_I_KNOW_API_IS_SUBJECT_TO_CHANGE
#include <polkitagent/polkitagent.h>
#include <glib-unix.h>
#include <signal.h>
#include <string.h>
#include <sys/prctl.h>
#include <unistd.h>

#define MAX_ATTEMPTS 3

typedef struct {
    PolkitAgentListener parent;
    GTask *active;
    const char *executable;
} SpectreListener;

typedef PolkitAgentListenerClass SpectreListenerClass;
G_DEFINE_TYPE(SpectreListener, spectre_listener, POLKIT_AGENT_TYPE_LISTENER)

typedef struct {
    PolkitIdentity *identity;
    PolkitAgentSession *session;
    GSubprocess *dialog;
    GSource *cancel_source;
    gchar *message;
    gchar *cookie;
    guint attempt;
    gboolean finished;
} Request;

static void stop_dialog(Request *request)
{
    if (request->dialog != NULL) {
        g_subprocess_force_exit(request->dialog);
        g_clear_object(&request->dialog);
    }
}

static void free_request(gpointer data)
{
    Request *request = data;
    g_clear_object(&request->identity);
    g_free(request->message);
    g_free(request->cookie);
    g_free(request);
}

static void finish_request(GTask *task, gboolean success, gboolean cancelled)
{
    Request *request = g_task_get_task_data(task);
    if (request->finished)
        return;
    request->finished = TRUE;

    if (request->cancel_source != NULL) {
        g_source_destroy(request->cancel_source);
        g_clear_pointer(&request->cancel_source, g_source_unref);
    }
    stop_dialog(request);
    if (request->session != NULL) {
        g_signal_handlers_disconnect_by_data(request->session, task);
        polkit_agent_session_cancel(request->session);
        g_clear_object(&request->session);
    }

    SpectreListener *listener = g_task_get_source_object(task);
    listener->active = NULL;
    if (success)
        g_message("System authentication succeeded");
    else if (cancelled)
        g_message("System authentication cancelled");
    else
        g_message("System authentication failed");
    if (success)
        g_task_return_boolean(task, TRUE);
    else if (cancelled)
        g_task_return_new_error(task, POLKIT_ERROR, POLKIT_ERROR_CANCELLED,
                                "Authentication cancelled");
    else
        g_task_return_new_error(task, POLKIT_ERROR, POLKIT_ERROR_FAILED,
                                "Authentication failed");
    g_object_unref(task);
}

static gboolean authority_cancelled(GCancellable *cancellable, gpointer data)
{
    (void)cancellable;
    finish_request(G_TASK(data), FALSE, TRUE);
    return G_SOURCE_REMOVE;
}

static void dialog_finished(GObject *source, GAsyncResult *result, gpointer data)
{
    g_autoptr(GTask) task = data;
    Request *request = g_task_get_task_data(task);
    GSubprocess *dialog = G_SUBPROCESS(source);
    g_autofree gchar *response = NULL;
    gboolean read = g_subprocess_communicate_utf8_finish(dialog, result, &response, NULL, NULL);
    if (!request->finished && request->dialog == dialog) {
        g_clear_object(&request->dialog);
        if (read && response != NULL && g_subprocess_get_successful(dialog))
            polkit_agent_session_response(request->session, response);
        else
            finish_request(task, FALSE, TRUE);
    }
    if (response != NULL)
        explicit_bzero(response, strlen(response));
}

static void session_request(PolkitAgentSession *session, const gchar *prompt,
                            gboolean echo, gpointer data)
{
    (void)session;
    GTask *task = G_TASK(data);
    SpectreListener *listener = g_task_get_source_object(task);
    Request *request = g_task_get_task_data(task);
    const gchar *name = polkit_unix_user_get_name(POLKIT_UNIX_USER(request->identity));
    g_autoptr(GError) error = NULL;
    g_autoptr(GSubprocessLauncher) launcher =
        g_subprocess_launcher_new(G_SUBPROCESS_FLAGS_STDOUT_PIPE);
    g_subprocess_launcher_unsetenv(launcher, "BHOO_INPUT_SCRIPT");
    g_subprocess_launcher_unsetenv(launcher, "BHOO_PROFILE");

    // Treat all PAM responses as sensitive, even if an individual prompt permits echo.
    (void)echo;
    stop_dialog(request);
    request->dialog = g_subprocess_launcher_spawn(
        launcher, &error, listener->executable, "--authenticate", request->message,
        name != NULL ? name : "Administrator", prompt,
        request->attempt > 1 ? "retry" : "initial", NULL);
    if (request->dialog == NULL) {
        g_warning("Could not start authentication dialog: %s", error->message);
        finish_request(task, FALSE, FALSE);
        return;
    }
    g_subprocess_communicate_utf8_async(request->dialog, NULL, NULL,
                                       dialog_finished, g_object_ref(task));
}

static void begin_attempt(GTask *task);

static void session_completed(PolkitAgentSession *session, gboolean success, gpointer data)
{
    GTask *task = G_TASK(data);
    Request *request = g_task_get_task_data(task);
    g_signal_handlers_disconnect_by_data(session, task);
    g_clear_object(&request->session);
    stop_dialog(request);

    if (success || request->attempt >= MAX_ATTEMPTS)
        finish_request(task, success, FALSE);
    else {
        g_message("System authentication rejected; retrying");
        begin_attempt(task);
    }
}

static void begin_attempt(GTask *task)
{
    Request *request = g_task_get_task_data(task);
    request->attempt++;
    request->session = polkit_agent_session_new(request->identity, request->cookie);
    g_signal_connect(request->session, "request", G_CALLBACK(session_request), task);
    g_signal_connect(request->session, "completed", G_CALLBACK(session_completed), task);
    polkit_agent_session_initiate(request->session);
}

static void initiate(PolkitAgentListener *base, const gchar *action, const gchar *message,
                     const gchar *icon, PolkitDetails *details, const gchar *cookie,
                     GList *identities, GCancellable *cancellable,
                     GAsyncReadyCallback callback, gpointer data)
{
    (void)action;
    (void)icon;
    (void)details;
    SpectreListener *listener = (SpectreListener *)base;
    GTask *task = g_task_new(base, cancellable, callback, data);
    g_task_set_check_cancellable(task, FALSE);
    PolkitIdentity *identity = NULL;
    for (GList *item = identities; item != NULL; item = item->next) {
        if (!POLKIT_IS_UNIX_USER(item->data))
            continue;
        if (identity == NULL)
            identity = item->data;
        if (polkit_unix_user_get_uid(item->data) == (gint)getuid()) {
            identity = item->data;
            break;
        }
    }

    if (listener->active != NULL || identity == NULL) {
        g_task_return_new_error(task, POLKIT_ERROR, POLKIT_ERROR_FAILED,
                                listener->active != NULL ? "Another authentication is active" :
                                                 "No supported administrator account");
        g_object_unref(task);
        return;
    }

    listener->active = task;
    Request *request = g_new0(Request, 1);
    request->identity = g_object_ref(identity);
    request->message = g_strdup(message);
    request->cookie = g_strdup(cookie);
    g_task_set_task_data(task, request, free_request);
    if (cancellable != NULL) {
        request->cancel_source = g_cancellable_source_new(cancellable);
        g_source_set_callback(request->cancel_source, G_SOURCE_FUNC(authority_cancelled), task, NULL);
        g_source_attach(request->cancel_source, g_task_get_context(task));
    }
    begin_attempt(task);
}

static gboolean initiate_finish(PolkitAgentListener *listener, GAsyncResult *result, GError **error)
{
    g_return_val_if_fail(g_task_is_valid(result, listener), FALSE);
    return g_task_propagate_boolean(G_TASK(result), error);
}

static void spectre_listener_class_init(SpectreListenerClass *klass)
{
    klass->initiate_authentication = initiate;
    klass->initiate_authentication_finish = initiate_finish;
}

static void spectre_listener_init(SpectreListener *listener)
{
    (void)listener;
}

static gboolean quit_agent(gpointer data)
{
    g_main_loop_quit(data);
    return G_SOURCE_CONTINUE;
}

int spectre_polkit_run(const char *executable)
{
    if (geteuid() == 0 || prctl(PR_SET_DUMPABLE, 0) != 0)
        return 2;

    g_autoptr(GError) error = NULL;
    g_autoptr(PolkitSubject) subject = polkit_unix_session_new_for_process_sync(getpid(), NULL, &error);
    if (subject == NULL) {
        g_printerr("Could not locate Wisp's login session: %s\n", error->message);
        return 2;
    }

    g_autoptr(PolkitAgentListener) listener = g_object_new(spectre_listener_get_type(), NULL);
    ((SpectreListener *)listener)->executable = executable;
    gpointer registration = polkit_agent_listener_register(
        listener, POLKIT_AGENT_REGISTER_FLAGS_NONE, subject,
        "/org/spectreos/Polkit/AuthenticationAgent", NULL, &error);
    if (registration == NULL) {
        g_printerr("Could not register the Bhoo authentication agent: %s\n", error->message);
        return 2;
    }

    g_autoptr(GMainLoop) loop = g_main_loop_new(NULL, FALSE);
    guint sigterm = g_unix_signal_add(SIGTERM, quit_agent, loop);
    guint sigint = g_unix_signal_add(SIGINT, quit_agent, loop);
    g_message("Bhoo authentication agent registered");
    g_main_loop_run(loop);
    g_source_remove(sigterm);
    g_source_remove(sigint);
    GTask *active = ((SpectreListener *)listener)->active;
    if (active != NULL)
        finish_request(active, FALSE, TRUE);
    polkit_agent_listener_unregister(registration);
    return 0;
}
