codes! {
    /// Raised where a dashboard was asked for by a name no generated dashboard has.
    NO_SUCH_DASHBOARD = "METRICS-1" {
        severity: Error,
        status: 404,
        since: "0.20.0",
        meaning: "No dashboard generated from the stack has that name. A dashboard is \
            generated for each service that declares an exporter, and one named stack.",
        remedy: "Run lemonfiber metrics show to list the dashboards, and ask for one by the \
            name it lists.",
        household: fault,
    }
    /// Raised where a dashboard was asked to be drawn over a range outside what is kept.
    NO_SUCH_RANGE = "METRICS-2" {
        severity: Error,
        status: 400,
        since: "0.20.0",
        meaning: "A dashboard is drawn over whole seconds from 300 to the days metrics are \
            kept, and the range asked for is not one of them.",
        remedy: "Ask for a range from 300 seconds to the days kept, or none for a day.",
        household: fault,
    }
}
