use crate::models::{datetime_to_date_key, LineItem};
use chrono::{DateTime, Utc};
use csv::ReaderBuilder;
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

#[derive(Debug, Clone)]
pub struct ColumnMapping {
    pub order_id: usize,
    pub created_at: usize,
    pub customer_email: Option<usize>,
    pub customer_id: Option<usize>,
    pub lineitem_name: usize,
    pub lineitem_quantity: usize,
    pub lineitem_price: usize,
    pub lineitem_discount: Option<usize>,
    pub lineitem_tax: Option<usize>,
    pub refund_amount: Option<usize>,
}

impl ColumnMapping {
    pub fn detect<R: Read>(reader: &mut csv::Reader<R>) -> Result<Self, String> {
        let headers = reader.headers().map_err(|e| format!("Failed to read headers: {}", e))?;
        let headers_lower: Vec<String> = headers.iter().map(|s| s.to_lowercase()).collect();

        let mut mapping = ColumnMapping {
            order_id: 0,
            created_at: 0,
            customer_email: None,
            customer_id: None,
            lineitem_name: 0,
            lineitem_quantity: 0,
            lineitem_price: 0,
            lineitem_discount: None,
            lineitem_tax: None,
            refund_amount: None,
        };

        // Try multiple column name variants
        let order_variants = ["name", "order name", "order_id", "order id", "order number"];
        mapping.order_id = find_column(&headers_lower, &order_variants)
            .ok_or_else(|| format!("Order ID column not found. Tried: {:?}", order_variants))?;

        let created_variants = ["created at", "created_at", "date", "order date", "created"];
        mapping.created_at = find_column(&headers_lower, &created_variants)
            .ok_or_else(|| format!("Created at column not found. Tried: {:?}", created_variants))?;

        let email_variants = ["email", "customer email", "billing email"];
        mapping.customer_email = find_column(&headers_lower, &email_variants);

        let customer_id_variants = ["customer id", "customer_id", "customer"];
        mapping.customer_id = find_column(&headers_lower, &customer_id_variants);

        let name_variants = ["lineitem name", "lineitem_name", "product name", "product", "name"];
        mapping.lineitem_name = find_column(&headers_lower, &name_variants)
            .ok_or_else(|| format!("Line item name column not found. Tried: {:?}", name_variants))?;

        let qty_variants = ["lineitem quantity", "lineitem_quantity", "quantity", "qty"];
        mapping.lineitem_quantity = find_column(&headers_lower, &qty_variants)
            .ok_or_else(|| format!("Line item quantity column not found. Tried: {:?}", qty_variants))?;

        let price_variants = ["lineitem price", "lineitem_price", "price", "unit price"];
        mapping.lineitem_price = find_column(&headers_lower, &price_variants)
            .ok_or_else(|| format!("Line item price column not found. Tried: {:?}", price_variants))?;

        mapping.lineitem_discount = find_column(&headers_lower, &["lineitem discount", "lineitem_discount", "discount"]);
        mapping.lineitem_tax = find_column(&headers_lower, &["lineitem tax", "lineitem_tax", "tax"]);
        mapping.refund_amount = find_column(&headers_lower, &["refund amount", "refund_amount", "refund"]);

        Ok(mapping)
    }

    pub fn parse_row(&self, record: &csv::StringRecord, tz_offset: i32) -> Result<LineItem, String> {
        let get_field = |idx: usize| -> Result<String, String> {
            record.get(idx)
                .ok_or_else(|| format!("Missing column at index {}", idx))
                .map(|s| s.to_string())
        };

        let order_key = get_field(self.order_id)?;
        
        let created_str = get_field(self.created_at)?;
        let created_at = parse_datetime(&created_str)
            .map_err(|e| format!("Failed to parse date '{}': {}", created_str, e))?;
        let date_key = datetime_to_date_key(&created_at, tz_offset);

        let customer_key = if let Some(idx) = self.customer_email {
            record.get(idx)
                .map(|s| s.to_lowercase().trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_default()
        } else if let Some(idx) = self.customer_id {
            record.get(idx)
                .map(|s| s.trim().to_string())
                .unwrap_or_default()
        } else {
            String::new()
        };

        let product_name = get_field(self.lineitem_name)?;
        
        let quantity_str = get_field(self.lineitem_quantity)?;
        let quantity = quantity_str.trim()
            .parse::<u32>()
            .map_err(|e| format!("Invalid quantity '{}': {}", quantity_str, e))?;

        let price_str = get_field(self.lineitem_price)?;
        let price_cents = parse_currency_to_cents(&price_str)
            .map_err(|e| format!("Invalid price '{}': {}", price_str, e))?;

        let discount_cents = self.lineitem_discount
            .and_then(|idx| record.get(idx))
            .map(|s| parse_currency_to_cents(s).unwrap_or(0))
            .unwrap_or(0);

        let tax_cents = self.lineitem_tax
            .and_then(|idx| record.get(idx))
            .map(|s| parse_currency_to_cents(s).unwrap_or(0))
            .unwrap_or(0);

        let refund_cents = self.refund_amount
            .and_then(|idx| record.get(idx))
            .map(|s| parse_currency_to_cents(s).unwrap_or(0))
            .unwrap_or(0);

        Ok(LineItem {
            order_key,
            created_at: date_key,
            customer_key,
            product_name,
            quantity,
            price_cents,
            discount_cents,
            tax_cents,
            refund_cents,
        })
    }
}

fn find_column(headers: &[String], variants: &[&str]) -> Option<usize> {
    for variant in variants {
        if let Some(idx) = headers.iter().position(|h| h.contains(variant)) {
            return Some(idx);
        }
    }
    None
}

fn parse_datetime(s: &str) -> Result<DateTime<Utc>, String> {
    // Try multiple date formats
    let formats = [
        "%Y-%m-%d %H:%M:%S %z",
        "%Y-%m-%d %H:%M:%S",
        "%Y-%m-%dT%H:%M:%S%z",
        "%Y-%m-%dT%H:%M:%S",
        "%Y-%m-%d",
        "%m/%d/%Y %H:%M:%S",
        "%m/%d/%Y",
    ];

    for fmt in &formats {
        if let Ok(dt) = chrono::DateTime::parse_from_str(s, fmt) {
            return Ok(dt.with_timezone(&Utc));
        }
        if let Ok(dt) = chrono::NaiveDateTime::parse_from_str(s, fmt) {
            return Ok(DateTime::from_naive_utc_and_offset(dt, Utc));
        }
        if let Ok(d) = chrono::NaiveDate::parse_from_str(s, fmt) {
            return Ok(d.and_hms_opt(0, 0, 0).unwrap().and_utc().into());
        }
    }

    Err(format!("Could not parse date: {}", s))
}

pub fn parse_currency_to_cents(s: &str) -> Result<i64, String> {
    let cleaned = s.trim()
        .replace("$", "")
        .replace(",", "")
        .replace("USD", "")
        .replace("CAD", "")
        .replace("EUR", "")
        .replace("GBP", "")
        .trim()
        .to_string();

    let value: f64 = cleaned.parse()
        .map_err(|e| format!("Invalid currency value '{}': {}", s, e))?;
    
    Ok((value * 100.0).round() as i64)
}

pub fn parse_csv<P: AsRef<Path>>(
    path: P,
    tz_offset: i32,
) -> Result<Vec<LineItem>, String> {
    let file = File::open(path).map_err(|e| format!("Failed to open file: {}", e))?;
    let reader = BufReader::new(file);
    let mut csv_reader = ReaderBuilder::new()
        .has_headers(true)
        .from_reader(reader);

    let mapping = ColumnMapping::detect(&mut csv_reader)?;

    let mut items = Vec::new();
    let mut row_num = 0;
    let mut errors = Vec::new();

    for result in csv_reader.records() {
        row_num += 1;
        match result {
            Ok(record) => {
                match mapping.parse_row(&record, tz_offset) {
                    Ok(item) => items.push(item),
                    Err(e) => {
                        errors.push(format!("Row {}: {}", row_num, e));
                        if errors.len() > 10 {
                            break;
                        }
                    }
                }
            }
            Err(e) => {
                errors.push(format!("Row {}: CSV parse error: {}", row_num, e));
                if errors.len() > 10 {
                    break;
                }
            }
        }
    }

    if !errors.is_empty() && items.is_empty() {
        return Err(format!("Failed to parse any rows. Errors:\n{}", errors.join("\n")));
    }

    if !errors.is_empty() {
        eprintln!("Warning: {} parse errors (showing first 10):", errors.len());
        for err in &errors[..errors.len().min(10)] {
            eprintln!("  {}", err);
        }
    }

    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_currency() {
        assert_eq!(parse_currency_to_cents("$10.50").unwrap(), 1050);
        assert_eq!(parse_currency_to_cents("1,234.56").unwrap(), 123456);
        assert_eq!(parse_currency_to_cents("10").unwrap(), 1000);
        assert_eq!(parse_currency_to_cents("0.99").unwrap(), 99);
    }
}
