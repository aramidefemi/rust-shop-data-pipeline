let revenueChart, segmentChart;

async function formatCurrency(cents) {
    return new Intl.NumberFormat('en-US', {
        style: 'currency',
        currency: 'USD',
        minimumFractionDigits: 2
    }).format(cents / 100);
}

async function loadData() {
    try {
        const [summaryRes, revenueRes, productsRes, customersRes] = await Promise.all([
            fetch('/api/summary'),
            fetch('/api/revenue_by_day'),
            fetch('/api/top_products'),
            fetch('/api/customers')
        ]);

        if (!summaryRes.ok || !revenueRes.ok || !productsRes.ok || !customersRes.ok) {
            throw new Error('Failed to load data');
        }

        const summary = await summaryRes.json();
        const revenue = await revenueRes.json();
        const products = await productsRes.json();
        const customers = await customersRes.json();

        renderBanner(summary.summary);
        renderCards(summary.summary);
        renderRevenueChart(revenue.data);
        renderSegmentChart(customers.segments);
        renderProductsTable(products.by_revenue);
        renderCustomersTable(customers.top_customers);

    } catch (error) {
        document.getElementById('banner').innerHTML = 
            `<div class="error">Error loading data: ${error.message}</div>`;
    }
}

function renderBanner(summary) {
    const banner = document.getElementById('banner');
    banner.innerHTML = `
        <h2>Performance Metrics</h2>
        <div class="stats">
            <div class="stat">
                <div class="stat-label">Rows Processed</div>
                <div class="stat-value">${summary.total_line_items.toLocaleString()}</div>
            </div>
            <div class="stat">
                <div class="stat-label">Parse Time</div>
                <div class="stat-value">${summary.parse_time_ms}ms</div>
            </div>
            <div class="stat">
                <div class="stat-label">Compute Time</div>
                <div class="stat-value">${summary.compute_time_ms}ms</div>
            </div>
            <div class="stat">
                <div class="stat-label">Total Time</div>
                <div class="stat-value">${summary.total_time_ms}ms</div>
            </div>
            <div class="stat">
                <div class="stat-label">Throughput</div>
                <div class="stat-value">${Math.round(summary.rows_per_second).toLocaleString()}/sec</div>
            </div>
        </div>
    `;
}

function renderCards(summary) {
    const cards = document.getElementById('cards');
    cards.innerHTML = `
        <div class="card">
            <h2>Total Orders</h2>
            <div class="value">${summary.total_orders.toLocaleString()}</div>
        </div>
        <div class="card">
            <h2>Gross Revenue</h2>
            <div class="value currency">$${(summary.gross_revenue_cents / 100).toLocaleString('en-US', {minimumFractionDigits: 2, maximumFractionDigits: 2})}</div>
        </div>
        <div class="card">
            <h2>Average Order Value</h2>
            <div class="value currency">$${(summary.aov_cents / 100).toLocaleString('en-US', {minimumFractionDigits: 2, maximumFractionDigits: 2})}</div>
        </div>
        <div class="card">
            <h2>Unique Customers</h2>
            <div class="value">${summary.unique_customers.toLocaleString()}</div>
        </div>
        <div class="card">
            <h2>Repeat Rate</h2>
            <div class="value">${(summary.repeat_customer_rate * 100).toFixed(1)}%</div>
            <div class="label">Customers with 2+ orders</div>
        </div>
    `;
}

function renderRevenueChart(data) {
    const ctx = document.getElementById('revenueChart').getContext('2d');
    
    if (revenueChart) {
        revenueChart.destroy();
    }

    revenueChart = new Chart(ctx, {
        type: 'line',
        data: {
            labels: data.map(d => d.day),
            datasets: [{
                label: 'Revenue',
                data: data.map(d => d.revenue_cents / 100),
                borderColor: '#667eea',
                backgroundColor: 'rgba(102, 126, 234, 0.1)',
                tension: 0.4,
                fill: true
            }, {
                label: '7-Day Moving Average',
                data: data.map(d => d.ma7_cents / 100),
                borderColor: '#764ba2',
                backgroundColor: 'rgba(118, 75, 162, 0.1)',
                tension: 0.4,
                borderDash: [5, 5],
                fill: false
            }]
        },
        options: {
            responsive: true,
            maintainAspectRatio: true,
            plugins: {
                legend: {
                    display: true,
                    position: 'top'
                },
                tooltip: {
                    callbacks: {
                        label: function(context) {
                            return context.dataset.label + ': $' + context.parsed.y.toFixed(2);
                        }
                    }
                }
            },
            scales: {
                y: {
                    beginAtZero: true,
                    ticks: {
                        callback: function(value) {
                            return '$' + value.toFixed(0);
                        }
                    }
                }
            }
        }
    });
}

function renderSegmentChart(segments) {
    const ctx = document.getElementById('segmentChart').getContext('2d');
    
    if (segmentChart) {
        segmentChart.destroy();
    }

    const colors = {
        'VIP': '#ffd700',
        'Loyal': '#4caf50',
        'New': '#2196f3',
        'At Risk': '#ff9800',
        'Lost': '#9e9e9e'
    };

    segmentChart = new Chart(ctx, {
        type: 'doughnut',
        data: {
            labels: segments.map(s => s.segment),
            datasets: [{
                data: segments.map(s => s.count),
                backgroundColor: segments.map(s => colors[s.segment] || '#ccc'),
                borderWidth: 2,
                borderColor: '#fff'
            }]
        },
        options: {
            responsive: true,
            maintainAspectRatio: true,
            plugins: {
                legend: {
                    display: true,
                    position: 'right'
                },
                tooltip: {
                    callbacks: {
                        label: function(context) {
                            const total = segments.reduce((sum, s) => sum + s.count, 0);
                            const pct = total > 0 ? (context.parsed / total * 100).toFixed(1) : 0;
                            return context.label + ': ' + context.parsed + ' (' + pct + '%)';
                        }
                    }
                }
            }
        }
    });
}

function renderProductsTable(products) {
    const tbody = document.querySelector('#productsTable tbody');
    tbody.innerHTML = products.map(p => `
        <tr>
            <td>${p.name}</td>
            <td class="currency">$${(p.revenue_cents / 100).toLocaleString('en-US', {minimumFractionDigits: 2, maximumFractionDigits: 2})}</td>
            <td>${p.quantity.toLocaleString()}</td>
        </tr>
    `).join('');
}

function renderCustomersTable(customers) {
    const tbody = document.querySelector('#customersTable tbody');
    tbody.innerHTML = customers.map(c => `
        <tr>
            <td>${c.customer_key || '(no email)'}</td>
            <td>${c.orders}</td>
            <td class="currency">$${(c.total_spent_cents / 100).toLocaleString('en-US', {minimumFractionDigits: 2, maximumFractionDigits: 2})}</td>
            <td>${c.recency_days}</td>
        </tr>
    `).join('');
}

// Load data on page load
loadData();
