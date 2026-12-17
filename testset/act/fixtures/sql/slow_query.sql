SELECT customer_id, sum(total_cents)
FROM orders
WHERE status = 'paid' AND created_at >= now() - interval '30 days'
GROUP BY customer_id
ORDER BY 2 DESC
LIMIT 50;
-- takes about 9 seconds
