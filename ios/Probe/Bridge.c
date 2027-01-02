#include <Python.h>
#include <stdio.h>
#include <string.h>

// Serialized by the Swift actor. The interpreter and modules are in the signed app.
// Only return the URL in memory. Never log its query or the provider's error payload.
char *musica_resolve(const char *home, const char *video) {
    const int initialized = Py_IsInitialized();
    PyGILState_STATE gil = PyGILState_UNLOCKED;
    if (initialized) {
        gil = PyGILState_Ensure();
    } else {
        PyConfig config;
        PyConfig_InitIsolatedConfig(&config);
        config.write_bytecode = 0;
        config.install_signal_handlers = 0;
        config.use_environment = 0;
        PyStatus status = PyConfig_SetBytesString(&config, &config.home, home);
        if (!PyStatus_Exception(status)) status = Py_InitializeFromConfig(&config);
        PyConfig_Clear(&config);
        if (PyStatus_Exception(status)) {
            fprintf(stderr, "Musica: Python initialization failed\n");
            return NULL;
        }
    }
    PyObject *module = PyImport_ImportModule("musica_stream");
    PyObject *value = module ? PyObject_CallMethod(module, "resolve", "s", video) : NULL;
    const char *raw = value ? PyUnicode_AsUTF8(value) : NULL;
    char *copy = raw ? strdup(raw) : NULL;
    if (PyErr_Occurred()) {
        PyObject *error = PyErr_GetRaisedException();
        fprintf(stderr, "Musica: %s\n", Py_TYPE(error)->tp_name);
        if (PyErr_GivenExceptionMatches(error, PyExc_ImportError)) {
            PyObject *name = PyObject_GetAttrString(error, "name");
            if (name && PyUnicode_Check(name)) fprintf(stderr, "Musica: module %s\n", PyUnicode_AsUTF8(name));
            Py_XDECREF(name);
        }
        Py_DECREF(error);
    }
    Py_XDECREF(value);
    Py_XDECREF(module);
    if (initialized) PyGILState_Release(gil);
    else PyEval_SaveThread();
    return copy;
}
