mod common;

use dispatchly::{
    clock,
    services::{
        board, dispatch,
        orders::{self, Action, OrderInput},
        pricing::{TariffCache, update_band_fee},
        remittance, riders,
    },
};

fn input(t: &dispatchly::services::pricing::Tariff) -> OrderInput {
    OrderInput {
        merchant_name: "Ronke's Closet".into(),
        merchant_phone: "08023341190".into(),
        pickup_area_id: common::area(t, "Yaba"),
        pickup_address: "14 Herbert Macaulay Way".into(),
        customer_name: "Bisi Adewale".into(),
        customer_phone: "08031234567".into(),
        dropoff_area_id: common::area(t, "Victoria Island"),
        dropoff_address: "Plot 5, Adeola Odeku".into(),
        distance_km: 13.0,
        express: false,
        cod_kobo: 2_000_000,
        notes: String::new(),
    }
}

#[test]
fn new_order_gets_reference_fee_and_timeline() {
    let conn = common::seeded();
    let t = common::tariff(&conn);
    let id = orders::create(&conn, &t, &input(&t), "Tolulope Adebayo").unwrap();
    let order = orders::get(&conn, id).unwrap();
    assert_eq!(order.reference, orders::reference_for(id));
    assert_eq!(order.status, "pending");
    assert_eq!(order.fee_kobo, 250_000 + 120_000 + 50_000);
    let events = orders::timeline(&conn, id).unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].note, "Order received");
}

#[test]
fn rider_flow_records_cash_collected() {
    let conn = common::seeded();
    let t = common::tariff(&conn);
    let id = orders::create(&conn, &t, &input(&t), "Tolulope Adebayo").unwrap();
    let musa = common::rider_id(&conn, "Musa Abdullahi");
    conn.execute("UPDATE orders SET rider_id = ?1, status = 'assigned' WHERE id = ?2", (musa, id)).unwrap();

    assert!(orders::transition(&conn, id, Action::PickedUp, None, "Musa Abdullahi").unwrap());
    assert!(orders::transition(&conn, id, Action::Delivered, Some(1_950_000), "Musa Abdullahi").unwrap());
    let order = orders::get(&conn, id).unwrap();
    assert_eq!(order.status, "delivered");
    assert_eq!(order.cash_collected_kobo, 1_950_000);
    assert_eq!(orders::timeline(&conn, id).unwrap().len(), 3);
}

#[test]
fn cancelled_orders_cannot_be_picked_up() {
    let conn = common::seeded();
    let t = common::tariff(&conn);
    let id = orders::create(&conn, &t, &input(&t), "Ngozi Eze").unwrap();
    assert!(orders::transition(&conn, id, Action::Cancel, None, "Ngozi Eze").unwrap());
    assert!(!orders::transition(&conn, id, Action::PickedUp, None, "Ngozi Eze").unwrap());
    assert_eq!(orders::get(&conn, id).unwrap().status, "cancelled");
}

#[test]
fn order_detail_shows_customers_own_phone() {
    let conn = common::seeded();
    let id: i64 = conn
        .query_row("SELECT id FROM orders WHERE customer_name = 'Adaeze Nwankwo'", [], |r| r.get(0))
        .unwrap();
    let order = orders::get(&conn, id).unwrap();
    assert_eq!(order.reference, "DL-24002");
    let user = dispatchly::auth::authenticate(&conn, "tolu", dispatchly::seed::DEMO_PASSWORD)
        .unwrap()
        .expect("seeded dispatcher");
    let env = dispatchly::views::environment(std::path::Path::new("templates"));
    let template = env.get_template("order_detail.html").unwrap();
    let html = template
        .render(minijinja::context! { order => &order, user => &user, flash => Option::<dispatchly::auth::Flash>::None })
        .unwrap();
    assert!(html.contains(&order.customer_phone));
    let customer_card = html
        .split("data-testid=\"customer\"")
        .nth(1)
        .expect("customer card")
        .split("data-testid=")
        .nth(1)
        .map(|_| html.split("data-testid=\"customer\"").nth(1).unwrap())
        .unwrap_or_default();
    let customer_card = customer_card.split("data-testid=").next().unwrap_or(customer_card);
    assert!(customer_card.contains(&order.customer_phone));
    assert!(!customer_card.contains(&order.merchant_phone));
}

#[test]
fn board_lists_each_column() {
    let conn = common::seeded();
    let b = board::load(&conn, clock::today(), "").unwrap();
    assert_eq!(b.waiting.len(), 5);
    assert_eq!(b.on_the_road.len(), 7);
    let found = board::load(&conn, clock::today(), "Adaeze").unwrap();
    assert_eq!(found.waiting.len(), 1);
    assert_eq!(found.waiting[0].customer_name, "Adaeze Nwankwo");
}

#[test]
fn waiting_queue_is_oldest_first() {
    let conn = common::seeded();
    let b = board::load(&conn, clock::today(), "").unwrap();
    assert_eq!(b.waiting.len(), 5);
    for pair in b.waiting.windows(2) {
        assert!(
            pair[0].created_at <= pair[1].created_at,
            "waiting orders must be oldest first"
        );
    }
    assert_eq!(b.waiting.first().unwrap().customer_name, "Bisi Adewale");
    assert_eq!(b.waiting.last().unwrap().customer_name, "Segun Ojo");

    let t = common::tariff(&conn);
    let mut fresh = input(&t);
    fresh.customer_name = "Chinedu Eze".into();
    orders::create(&conn, &t, &fresh, "Tolulope Adebayo").unwrap();
    let b = board::load(&conn, clock::today(), "").unwrap();
    assert_eq!(b.waiting.len(), 6);
    for pair in b.waiting.windows(2) {
        assert!(
            pair[0].created_at <= pair[1].created_at,
            "waiting orders must stay oldest first after a new order"
        );
    }
    assert_eq!(b.waiting.first().unwrap().customer_name, "Bisi Adewale");
    assert_eq!(b.waiting.last().unwrap().customer_name, "Chinedu Eze");
}

#[tokio::test]
async fn assigning_respects_rider_limit() {
    let state = common::state();
    let (first, second, third, sule) = {
        let conn = state.db();
        let t = common::tariff(&conn);
        let a = orders::create(&conn, &t, &input(&t), "Tolulope Adebayo").unwrap();
        let b = orders::create(&conn, &t, &input(&t), "Tolulope Adebayo").unwrap();
        let c = orders::create(&conn, &t, &input(&t), "Tolulope Adebayo").unwrap();
        (a, b, c, common::rider_id(&conn, "Sule Ibrahim"))
    };

    assert_eq!(dispatch::assign(&state, first, sule, "Tolulope Adebayo").await.unwrap(), "Sule Ibrahim");
    assert_eq!(dispatch::assign(&state, second, sule, "Tolulope Adebayo").await.unwrap(), "Sule Ibrahim");
    let error = dispatch::assign(&state, third, sule, "Ngozi Eze").await.unwrap_err();
    assert!(matches!(
        &error,
        dispatch::AssignError::RiderFull { name: rider, capacity }
            if rider == "Sule Ibrahim" && *capacity == 2
    ));
    assert!(matches!(
        dispatch::assign(&state, first, sule, "Tolulope Adebayo").await,
        Err(dispatch::AssignError::NotWaiting(_))
    ));

    let conn = state.db();
    assert_eq!(orders::get(&conn, third).unwrap().status, "pending");
    assert_eq!(riders::active_jobs(&conn, sule).unwrap(), 2);
    let (actor, note): (String, String) = conn
        .query_row(
            "SELECT actor, note FROM order_events WHERE order_id = ?1 ORDER BY id DESC LIMIT 1",
            [third],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(actor, "Ngozi Eze");
    assert!(note.contains("Sule Ibrahim"));
}

#[tokio::test]
async fn concurrent_assignments_cannot_exceed_rider_limit() {
    let state = common::state();
    let (first, second, third, sule) = {
        let conn = state.db();
        let t = common::tariff(&conn);
        let a = orders::create(&conn, &t, &input(&t), "Tolulope Adebayo").unwrap();
        let b = orders::create(&conn, &t, &input(&t), "Tolulope Adebayo").unwrap();
        let c = orders::create(&conn, &t, &input(&t), "Tolulope Adebayo").unwrap();
        (a, b, c, common::rider_id(&conn, "Sule Ibrahim"))
    };
    dispatch::assign(&state, first, sule, "Tolulope Adebayo").await.unwrap();

    let (tolu, ngozi) = tokio::join!(
        dispatch::assign(&state, second, sule, "Tolulope Adebayo"),
        dispatch::assign(&state, third, sule, "Ngozi Eze")
    );
    let (loser_order, loser_actor, error) = match (&tolu, &ngozi) {
        (Ok(_), Err(error)) => (third, "Ngozi Eze", error),
        (Err(error), Ok(_)) => (second, "Tolulope Adebayo", error),
        _ => panic!("exactly one concurrent assignment must succeed"),
    };
    assert!(matches!(
        error,
        dispatch::AssignError::RiderFull { name: rider, capacity }
            if rider == "Sule Ibrahim" && *capacity == 2
    ));

    let conn = state.db();
    assert_eq!(riders::active_jobs(&conn, sule).unwrap(), 2);
    assert_eq!(orders::get(&conn, loser_order).unwrap().status, "pending");
    let (actor, note): (String, String) = conn
        .query_row(
            "SELECT actor, note FROM order_events WHERE order_id = ?1 ORDER BY id DESC LIMIT 1",
            [loser_order],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(actor, loser_actor);
    assert!(note.contains("Sule Ibrahim"));
}

#[test]
fn riders_page_lists_fleet_by_cash_descending() {
    let conn = common::seeded();
    let fleet = riders::list_by_cash(&conn).unwrap();
    assert!(!fleet.is_empty());
    for pair in fleet.windows(2) {
        assert!(pair[0].cash_on_hand_kobo >= pair[1].cash_on_hand_kobo, "riders must be sorted by cash descending");
    }
    let emeka = common::rider_id(&conn, "Emeka Obi");
    assert_eq!(fleet[0].rider.id, emeka);
    assert_eq!(fleet[0].rider.name, "Emeka Obi");
    let max_cash = fleet.iter().map(|r| r.cash_on_hand_kobo).max().unwrap();
    assert_eq!(fleet[0].cash_on_hand_kobo, max_cash);
}

#[test]
fn remittance_sheet_tracks_what_was_handed_in() {
    let conn = common::seeded();
    let yesterday = clock::today() - chrono::Duration::days(1);
    let musa = common::rider_id(&conn, "Musa Abdullahi");
    let row = |conn: &rusqlite::Connection| {
        remittance::day_sheet(conn, yesterday).unwrap().into_iter().find(|r| r.rider_id == musa).unwrap()
    };
    let before = row(&conn);
    assert_eq!(before.expected_kobo, 2_300_000);
    assert_eq!(before.received_kobo, 2_000_000);
    assert_eq!(before.outstanding_kobo, 300_000);

    remittance::record(&conn, musa, yesterday, 300_000, "Femi Ajayi", "balance").unwrap();
    assert_eq!(row(&conn).outstanding_kobo, 0);
    assert_eq!(riders::cash_on_hand(&conn, musa).unwrap(), 0);
}

#[test]
fn delivered_from_assigned_leaves_rider_jobs_and_marks_board() {
    let conn = common::seeded();
    let t = common::tariff(&conn);
    let mut fresh = input(&t);
    fresh.customer_name = "Chinelo Okoro".into();
    let id = orders::create(&conn, &t, &fresh, "Tolulope Adebayo").unwrap();
    let musa = common::rider_id(&conn, "Musa Abdullahi");
    conn.execute(
        "UPDATE orders SET rider_id = ?1, status = 'assigned', assigned_at = ?2 WHERE id = ?3",
        (musa, clock::to_db(clock::now()), id),
    )
    .unwrap();

    let jobs = riders::jobs(&conn, musa).unwrap();
    assert!(jobs.0.iter().any(|j| j.customer_name == "Chinelo Okoro"));

    assert!(orders::transition(&conn, id, Action::Delivered, None, "Musa Abdullahi").unwrap());
    let order = orders::get(&conn, id).unwrap();
    assert_eq!(order.status, "delivered");
    let delivered_at: Option<String> = conn
        .query_row("SELECT delivered_at FROM orders WHERE id = ?1", [id], |r| r.get(0))
        .unwrap();
    assert!(delivered_at.is_some());

    let jobs = riders::jobs(&conn, musa).unwrap();
    assert!(!jobs.0.iter().any(|j| j.customer_name == "Chinelo Okoro"));
    assert!(jobs.1.iter().any(|j| j.customer_name == "Chinelo Okoro"));

    let b = board::load(&conn, clock::today(), "").unwrap();
    assert!(b.delivered_today.iter().any(|o| o.customer_name == "Chinelo Okoro"));
    assert!(!b.on_the_road.iter().any(|o| o.customer_name == "Chinelo Okoro"));

    assert!(!orders::transition(&conn, id, Action::Delivered, None, "Musa Abdullahi").unwrap());
}

#[test]
fn updated_distance_band_fee_is_charged_and_displayed() {
    let conn = common::seeded();
    let cache = TariffCache::default();
    let before = cache.get(&conn).unwrap();
    let band = before.bands.iter().find(|b| b.label == "10 to 20 km").unwrap().id;
    update_band_fee(&conn, &cache, band, 150_000).unwrap();
    let t = cache.get(&conn).unwrap();

    let mut fresh = input(&t);
    fresh.dropoff_area_id = common::area(&t, "Surulere");
    fresh.dropoff_address = "22 Bode Thomas St".into();
    fresh.distance_km = 15.0;
    let id = orders::create(&conn, &t, &fresh, "Tolulope Adebayo").unwrap();
    let order = orders::get(&conn, id).unwrap();
    assert_eq!(order.band_fee_kobo, 150_000);
    assert_eq!(order.fee_kobo, 330_000);

    let user = dispatchly::auth::authenticate(&conn, "tolu", dispatchly::seed::DEMO_PASSWORD)
        .unwrap()
        .expect("seeded dispatcher");
    let env = dispatchly::views::environment(std::path::Path::new("templates"));
    let template = env.get_template("order_detail.html").unwrap();
    let html = template
        .render(minijinja::context! { order => &order, user => &user, flash => Option::<dispatchly::auth::Flash>::None })
        .unwrap();
    assert!(html.contains("₦1,500.00"));
    assert!(html.contains("data-fee-total=\"330000\""));
}
